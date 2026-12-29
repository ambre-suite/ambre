# AMBRE -- FEATURE: THE PICTURES OF A SHEET

**Type:** Vertical (feature)

> A user drops the photograph of a product on an order sheet. It stands where the user let it go,
> and it goes down with its row when a colleague inserts one above.

A picture shares the corner, the stack and the gestures of a chart
(`ambre-spec-trame-sheet-charts.md`). This document says what is its own.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The file of a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-404` | `OBS` | A picture MUST leave the device without the metadata of its file. | this spec section 3; `ZK-001` | `ambre_trame::logic::floating::media::tests::a_stored_picture_loses_its_metadata`; `ambre_trame::logic::floating::transfer::tests::an_imported_picture_loses_its_metadata` | none | verified |
| `TRAME-UI-407` | `OBS` | A copy of a workbook MUST name each picture by the address the key of the copy made. | this spec section 3; `DUP-008` | `ambre_trame::logic::duplicate::tests::a_copy_names_its_own_picture_files` | none | verified |
| `TRAME-UI-408` | `OBS` | The grid MUST draw a picture once its file came, and a box in its place until then. | this spec section 3 | `ambre_trame::logic::floating::media::tests::a_picture_in_view_is_fetched_once`; `ambre_trame::logic::floating::media::tests::a_picture_that_failed_is_asked_again_when_it_may_come`; `ambre_trame::ui::view::view_tests::floating::pictures::the_view_asks_for_the_pictures_it_shows`; `ambre_trame::ui::view::view_tests::floating::pictures::a_picture_draws_its_samples_or_says_it_has_none` | none | verified |

### 1.2 Bring a picture in

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-403` | `OBS` | Insert a picture MUST stand it on the active cell, selected, as one undo step. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::logic::floating::media::tests::a_picture_stands_once_its_file_is_stored`; `ambre_trame::logic::floating::media::tests::a_new_picture_keeps_its_shape_inside_a_bound`; `ambre_trame::ui::view::view_tests::floating::pictures::a_new_picture_stands_on_the_active_cell_selected` | none | verified |
| `TRAME-UI-405` | `OBS` | A picture MUST land on the sheet and the cell of the gesture, whatever the user does while its file travels. | this spec section 3 | `ambre_trame::logic::floating::media::tests::a_picture_lands_where_the_user_dropped_it` | none | verified |
| `TRAME-UI-406` | `OBS` | A file that is no picture, or that the relay did not store, MUST be left out, and the user told once. | this spec section 4 | `ambre_trame::logic::floating::media::tests::a_file_that_fails_leaves_the_others` | none | verified |
| `TRAME-UI-409` | `OBS` | A paste of a lone picture MUST stand it on the active cell. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::floating::pictures::a_page_with_no_text_is_a_picture`; `ambre_trame::logic::floating::media::tests::a_pasted_page_stands_its_picture`; `ambre_app::shell::trame_file_drop::tests::a_copied_picture_is_pasted_on_the_active_cell` | none | verified |
| `TRAME-UI-413` | `OBS` | A picture dropped on the grid MUST stand with its corner under the pointer. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::floating::pictures::a_drop_names_the_point_of_the_sheet`; `ambre_app::shell::trame_file_drop::tests::a_picture_dropped_on_the_grid_reaches_the_view`; `ambre_app::shell::trame_file_drop::tests::a_drop_the_sheet_cannot_take_says_why` | none | verified |

### 1.3 Change a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-410` | `OBS` | A picture MUST keep its shape in every resize. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::floating::pictures::a_corner_keeps_the_shape_of_a_picture` | none | verified |
| `TRAME-UI-411` | `OBS` | A key, a menu entry, a cut or a paste over a selected picture MUST act on the picture. | this spec section 4; `TRAME-UI-335` | `ambre_trame::ui::view::view_tests::floating::pictures::the_menu_of_a_picture_acts_on_it`; `ambre_trame::ui::view::view_tests::floating::pictures::a_picture_is_cut_copied_and_pasted`; `ambre_trame::tests::chrome_chart::each_command_of_a_picture_is_a_control_of_its_panel` | none | verified |
| `TRAME-UI-412` | `OBS` | A screen reader MUST hear the description of a picture, which its panel writes. | this spec section 4, ruled by the owner on 2026-12-28 | `ambre_trame::ui::view::view_tests::floating::pictures::a_picture_is_spoken_by_its_description`; `ambre_trame::tests::chrome_chart::the_panel_of_a_picture_writes_its_description` | none | verified |

* **Budget.** none of its own: the decoded pictures stay inside the cache a text document has
  (`1-Foundations/ambre-spec-budgets.md`).
* **Boundary.** `ZK-001`: the file is sealed as any media file, and its address in the sheet.
* **Verification.** 11 `verified`.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| exports a sheet with a picture to Excel | opens the file in Ambre | the file under a new address, sealed for Bob's workbook | the same picture on the same cell | `logic::floating::transfer::tests` |
| drops a picture on C4 | inserts a row above it | the corner on its cell, one line lower | the picture on C5 | `logic::floating::convergence_tests` |
| inserts a picture | looks at the sheet | nothing, until the file is stored | the picture on both screens at once | `logic::floating::media::tests` |

---

## 3. MODEL

**Container.** `floating_{sheet}`, the family of the charts. A picture has the kind `picture`, and
the address of its file under `media` (`ambre-spec-trame-schema.md section 5`).

**The file goes first.** The Logic thread cleans the file and sends it up. The sheet names it once
the relay stored it, so no colleague sees a frame with no file. The corner is taken at the gesture
and follows each edit of the lines meanwhile (`TRAME-UI-405`).

**The view asks for what it shows.** The Logic thread fetches each file once, and the converter
thread decodes it. The cache lets go of the pictures out of view.

**Files.** Excel, OpenDocument and PDF carry a picture (`TRAME-IO-135`, `TRAME-IO-137`,
`TRAME-IO-138`).

**Code:** `ambre_trame::logic::floating::media`, `ambre_convert::picture` for the shared rules, and
`ambre_trame::ui::view::pictures`.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| Insert a picture, in the creation bar, the "+" row of the panel, the menu of a cell and the palette | asks for a PNG or a JPEG file, and stands it on the active cell (`TRAME-UI-403`) |
| Ctrl+V of a lone picture | stands it on the active cell (`TRAME-UI-409`) |
| files dropped on the grid | each picture stands under the pointer, a step from the one before (`TRAME-UI-413`) |
| a drag of a corner | resizes the picture, its shape kept with no key held (`TRAME-UI-410`) |
| the bar beside a selected picture | Duplicate, Delete (`TRAME-UI-411`) |
| the secondary button, a long press, `Shift+F10` or the menu key | Cut, Copy and Paste, Duplicate, Bring to front, Send to back, Delete (`TRAME-UI-411`) |
| Width, Height, in the panel | the size of the picture on the sheet, which a drag changes (`TRAME-UI-412`) |
| Description, in the panel | the words of a screen reader (`TRAME-UI-412`) |

**A new picture** takes its own size, or the largest one of its shape inside 480 pixels.

**Text beside a picture goes to the cells**: a copy of cells often holds their picture.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The sheet names a file the relay holds | the record first, and the file behind it | a lost upload would leave every colleague an empty frame |
| A corner always keeps the shape | Shift keeps it, as for a chart | a stretched photograph is a mistake far more often than a wish |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A picture inside a cell.** V1, ruled by the owner on 2026-12-28.
