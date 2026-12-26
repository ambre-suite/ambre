# AMBRE -- FEATURE: CELL LINKS

**Type:** Vertical (feature)

> A user turns the name of a report into a link to it, and a teammate opens the report from the
> sheet. The cell still reads "Q3 report", and the address stays behind it.

A cell keeps its text and its link apart, as a spreadsheet does. A cell whose text is itself a web
address is a link too, with nothing stored (`TRAME-UI-216`).

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-070` | `INV` | An edit of the text of a cell MUST NOT change its link. | this spec section 3 | `ambre_trame::logic::links::tests::the_text_and_the_link_change_apart` -- the link reads the same after the text changed | none | verified |
| `TRAME-FEAT-071` | `INV` | A link MUST stay on its cell through an insert or a move of a line before it. | this spec section 3; `ambre-spec-trame-schema.md section 6` | `ambre_trame::logic::links::tests::a_link_follows_its_cell_and_goes_with_its_row` -- a row inserted above moves the link down with its cell | none | verified |
| `TRAME-FEAT-072` | `INV` | A deleted row or column MUST take the links of its cells with it. | this spec section 3 | `ambre_trame::logic::links::tests::a_link_follows_its_cell_and_goes_with_its_row` -- the delete of the row leaves the sheet with no link | none | verified |
| `TRAME-FEAT-073` | `INV` | The link of a merged block MUST sit on its top-left cell, whichever of its cells was active. | this spec section 3; `trame-cell-merges` | `ambre_trame::logic::links::tests::a_merged_block_keeps_its_link_on_its_master` -- a link set from the last cell of the block reads on its first cell | none | verified |
| `TRAME-FEAT-074` | `CONC` | Two users linking one cell at the same moment MUST both end on the same one of the two links. | this spec section 2 | `ambre_trame::logic::links::tests::two_peers_linking_one_cell_converge` -- after the exchange, both peers read one of the two addresses, the same | none | verified |
| `TRAME-FEAT-075` | `INV` | One link command MUST be one undo step. | this spec section 3 | `ambre_trame::logic::links::tests::one_undo_takes_a_link_off_whole` -- one undo takes off the link and the address it wrote as text, and one redo puts both back | none | verified |

### 1.2 Set or remove a link

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-076` | `POST` | Setting a link MUST leave its address as the link of the active cell. | this spec section 3 | `ambre_trame::logic::links::tests::a_link_set_on_a_cell_keeps_its_text` -- the cell reads the address, and the reply carries it for the panel | none | verified |
| `TRAME-FEAT-077` | `POST` | Setting a link on a cell with no text MUST give the cell the address as its text. | this spec section 3 | `ambre_trame::logic::links::tests::a_link_set_on_an_empty_cell_shows_its_address` -- the empty cell reads the address as its text | none | verified |
| `TRAME-FEAT-078` | `POST` | Removing a link, or setting a blank one, MUST leave the cell with no link. | this spec section 3 | `ambre_trame::logic::links::tests::the_text_and_the_link_change_apart` -- the removal leaves no link; `ambre_trame::logic::links::tests::a_link_that_changes_nothing_writes_nothing` -- a blank address takes the link off; `ambre_app::shell::trame_entries::a_link_is_set_in_its_field_and_removed_from_the_menu` | none | verified |
| `TRAME-FEAT-079` | `FRAME` | Setting a link on a cell that holds text, or removing one, MUST NOT change that text. | this spec section 3 | `ambre_trame::logic::links::tests::a_link_set_on_a_cell_keeps_its_text` -- the text reads the same after the link; `ambre_trame::logic::links::tests::the_text_and_the_link_change_apart` -- and after its removal | none | verified |
| `TRAME-FEAT-080` | `FAIL` | Given the link the cell already holds, setting it MUST change nothing. | this spec section 3 | `ambre_trame::logic::links::tests::a_link_that_changes_nothing_writes_nothing` -- the same address twice, and a removal of no link, write no delta | none | verified |

### 1.3 See and follow a link

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-226` | `OBS` | A link a peer set MUST show on its cell without a reload. | this spec section 3 | `ambre_trame::logic::links::tests::a_peer_takes_a_link_and_repaints_its_cell` -- the peer reads the link and repaints the cell | none | verified |
| `TRAME-UI-227` | `OBS` | The context panel MUST show the link of the active cell in a field, which writes a web address or a blank alone. | this spec section 4 | `ambre_trame::ui::panel::tests::the_link_field_writes_a_web_address_or_a_blank_alone` -- a web address sets, a blank removes, and any other text is refused with its reason; type-level -- the field reads the link of the active cell from the `StyleApplied` mirror alone; `ambre_app::shell::trame_entries::a_link_is_set_in_its_field_and_removed_from_the_menu` | none | verified |
| `TRAME-UI-228` | `OBS` | The context menu of a cell MUST offer to open its link when the host opens it, and to remove the link the cell stores. | this spec section 4; `UI-THREAD-017` | `ambre_trame::ui::commands::tests::the_cell_menu_offers_what_the_link_of_its_cell_allows` -- each state of the link adds its entries to the cell menu alone; `ambre_trame::ui::view::view_tests::a_stored_link_follows_from_the_press_and_from_the_menu` -- the view reads the state, and the entry follows the link | none | verified |

* **Budget.** none of its own. A window read reaches the link map once, and a cell with no link
  costs one lookup.
* **Boundary.** none of its own: a link is document content, and `ZK-001` seals every payload
  before it leaves the client. The view opens nothing itself: the host's one opener does
  (`UI-THREAD-017`, `UI-THREAD-052`).
* **Verification.** 14 `verified`.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| links B2 to an address | links B2 to another at the same moment | one of the two addresses | the same link on B2 (`TRAME-FEAT-074`) | `logic::links::tests::two_peers_linking_one_cell_converge` |
| links B2 | reads the sheet | the address under the key of B2 | B2 underlined, a link he can open (`TRAME-UI-226`) | `logic::links::tests::a_peer_takes_a_link_and_repaints_its_cell` |
| inserts a row above B2 | reads the sheet | the link under the unchanged key | the link on B3, with its text (`TRAME-FEAT-071`) | `logic::links::tests::a_link_follows_its_cell_and_goes_with_its_row` |

---

## 3. MODEL

**Container.** `links_{sheet}`, the address of each cell that stores a link under the key of the
cell (`ambre-spec-trame-schema.md section 3`). The cell map keeps the text, so an edit of one leaves
the other (`TRAME-FEAT-070`). The key is the pair of line elements, so the link follows its cell
through a sort, a move and an insert (`TRAME-FEAT-071`). A line delete purges it with the cell
(`TRAME-FEAT-072`).

**One register per cell.** Two users linking one cell race on one key, and the merge keeps one
writer's address whole (`TRAME-FEAT-074`).

**An address is untrusted.** A peer may write any text as an address. The document keeps it for an
export to carry. The view draws and follows a web address alone, by the host's own rule
(`UI-THREAD-017`): any other address is only offered for removal (`TRAME-UI-228`).

**Command** (`ambre_trame::message`): `SetCellLink { link }` on the active cell, `None` to remove.
**Reply:** a `StyleApplied` that carries the link of the active cell, which the panel field shows.

**Steps, when a link is set:**

1. read the master of the active cell, the cell itself when it is no merge (`TRAME-FEAT-073`);
2. treat a blank address as a removal, and a change to the link the cell holds as nothing
   (`TRAME-FEAT-080`);
3. write the address under the key of the cell, or delete the key under every live element;
4. give a cell with no text the address as its text (`TRAME-FEAT-077`);
5. commit once, so the gesture is one undo step (`TRAME-FEAT-075`), and repaint the cell.

**When the view hears of a link.** Each window answer carries the link of every cell. A peer's link
repaints the cells it reached, as a peer's style does (`TRAME-UI-226`).

**Code:** `ambre_trame::logic::links` holds the command and the read. `ambre_trame::ui::view::link`
reads the link a cell makes, and the panel field is in `ambre_trame::chrome::panel`.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the Link field of the panel's Cell section, then Enter or a move away | sets the link of the active cell, or removes it when blank (`TRAME-UI-227`) |
| Open link, in the context menu of a cell whose link the host opens | the host opens the address in a new tab (`TRAME-UI-228`) |
| Remove link, in the context menu of a cell that stores a link | removes it, and keeps the text (`TRAME-FEAT-078`) |
| a press on the cell with `Ctrl` or `Cmd` | follows the link (`TRAME-UI-217`) |

**Touch.** A touch screen has no modifier. A long press opens the context menu, whose Open link
follows the link.

**The field** shows the address the active cell stores. Text that is no web address keeps the field
marked invalid with its reason, and writes nothing (`TRAME-UI-227`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A map of links beside the cells | the address inside the text of the cell, as a `HYPERLINK` formula | the text and the address would race as one value, and a formula Trame cannot run shows its source |
| A map of links beside the cells | the address in the style register of the cell | a style write and a link write would race whole, and one would drop the other |
| The view follows a web address alone | following any stored address | a peer could store a `javascript:` address; the host's one rule keeps every application to one opener |
| A panel field and two menu entries | a modal link dialog | Prose sets a link from a field of its format bar, and no dialog of the suite asks for one address |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A link sets on the active cell alone.** A range takes no link in one gesture.
* **A copy, a paste and a fill carry no link.** A link stays on the cell it was set on.
* **A link to a place in the workbook.** An address names a web page alone.
* **The OpenDocument file.** An `.ods` import and export drop each link and report it. An Excel
  file carries links both ways (`features/ambre-spec-trame-import-export.md section 3`).
