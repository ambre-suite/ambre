# AMBRE -- FEATURE: TOILE PDF EXPORT

**Type:** Vertical (feature)

> Toile's half of the shared PDF export (`ambre-spec-pdf-export.md`): one page per slide, and the
> clip that keeps a page to its own frame.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The shared rules are `ambre-spec-pdf-export.md`,
`PDF-001` through `PDF-017`.

### 1.1 The file

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-IO-038` | `IO` | The bytes an export hands back MUST be a PDF document. | this spec section 3 | `ambre_toile::logic::interop::pdf_export::tests::export_yields_a_pdf` -- it asserts the `%PDF` header. Its second assertion, a length over 400 bytes, holds no row: a page with no content clears it too, section 6; `ambre_toile::logic::interop::pdf_export::tests::multiple_pages_serialize` -- a three-page export also starts with the `%PDF` header | none | verified |
| `TOILE-IO-030` | `IO` | A page MUST carry its own slide alone: content outside the frame MUST NOT reach it. | this spec section 3 | `ambre_toile::logic::state::presentation::pdf_tests::the_page_clip_leaves_the_neighbour_out` -- a shape in view of the page camera lies wholly outside the clip, which is the frame rect the walk takes as its region | none | verified |
| `TOILE-IO-031` | `IO` | A picture MUST reach the page as its pixels, never as a placeholder box. | this spec section 3 | `ambre_toile::logic::state::import::tests::a_picture_reaches_the_page_as_pixels` -- an imported picture is drawn as an image of its own size from the store the export fills, and as none from an empty store; `ambre_toile::logic::state::import::tests::a_recorded_page_decodes_its_picture` -- the page of the recording the Logic thread runs decodes the stored thumbnail, and the document it records carries the 8x8 pixels | none | verified |
| `TOILE-IO-100` | `IO` | A picture MUST reach the page at the resolution it was stored at. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_toile::logic::state::import::tests::a_deck_page_draws_the_stored_file_at_full_resolution` -- the page draws the opened 600 x 400 file whole, no thumbnail beside it; `ambre_toile::logic::state::import::tests::a_stored_file_that_did_not_open_falls_back_to_the_thumbnail_and_is_reported` -- a refused download or bytes that spell no picture draw the thumbnail, never a broken file, and the report counts the picture; `ambre_toile::logic::state::import::tests::a_deck_recording_takes_only_its_own_answers` -- an answer the recording did not ask for is dropped, and a wait that a second export settles still draws the thumbnail; `ambre_logic::pass_tests::a_deck_export_awaits_the_stored_file_of_its_picture` -- the export asks the Sync worker, waits without spinning the loop, then writes the file; `ambre_logic::pass_tests::a_deck_export_whose_stored_file_did_not_open_reports_the_fallback` -- the same through an error answer. The Sync worker refuses an altered blob or a wrong key (`SYNC-055`) | none | verified |

### 1.2 Export the deck as a PDF

That a page is drawn by the screen's own walk, is byte-stable, changes nothing and keeps its
characters is `ambre-spec-pdf-export.md section 1.1`. What a deck adds is the pagination.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-IO-039` | `POST` | An export MUST produce one page per slide the deck still resolves. | this spec section 3 | `ambre_toile::logic::state::presentation::pdf_tests::one_page_per_slide` -- it asserts two pages for a deck of two slides | none | verified |
| `TOILE-IO-040` | `POST` | The pages MUST follow the deck's playback order. | this spec section 3 | `ambre_toile::logic::state::presentation::pdf_tests::the_pages_follow_the_playback_order` -- the page clips are read back for one deck in both orders, so a sort by id or by creation fails one | none | verified |
| `TOILE-IO-041` | `POST` | A slide whose frame is gone MUST produce no page. | this spec section 3 | `ambre_toile::logic::state::presentation::pdf_tests::dangling_frame_is_skipped` -- it asserts one page for a deck of one live entry and one dangling one | none | verified |
| `TOILE-IO-042` | `POST` | Every slide page MUST be clipped. | this spec section 3 | `ambre_toile::logic::state::presentation::pdf_tests::one_page_per_slide` -- its second assertion: every page of the deck carries a clip. Which rect it carries is read by no test, and what the clip removes is `TOILE-IO-030` | none | verified |
| `TOILE-IO-043` | `POST` | A board whose deck is empty MUST export as a single page. | this spec section 3 | `ambre_toile::logic::state::presentation::pdf_tests::empty_deck_falls_back_to_one_page` -- it asserts one page for a board that carries a frame and no deck | none | verified |
| `TOILE-IO-044` | `POST` | That fallback page MUST NOT be clipped. | this spec section 3 | `ambre_toile::logic::state::presentation::pdf_tests::empty_deck_falls_back_to_one_page` -- its second assertion: the fallback page carries no clip. That it frames the whole board is asserted by nothing | none | verified |
| `TOILE-IO-045` | `POST` | A board with no content at all MUST produce no page. | this spec section 3 | `ambre_toile::logic::state::presentation::pdf_tests::empty_board_yields_no_pages` -- it asserts the empty page list on a fresh board | none | verified |
| `TOILE-IO-029` | `POST` | A user MUST be able to export the deck as a PDF. | this spec section 4 | `ambre_logic::dispatch::tests::a_deck_export_answers_with_the_file` -- it sends the menu's own command to a live board and reads the named file out of the answer; `ambre_toile::ui::menu_bar::tests::the_exports_home_in_the_ambre_menu_and_resolve_to_board_commands` -- the entry that sends it; `ambre_toile::logic::state::export::tests::the_deck_exports_as_a_pdf_document` -- the Logic handler; `ambre_app::shell::toile_entries::each_export_entry_asks_for_its_file` -- a press of the entry, in the menu and in the palette | none | verified |
| `TOILE-IO-046` | `FRAME` | An export MUST NOT move the viewer's own camera. | this spec section 3 | structural -- the page builder takes the board by shared reference and mints a fresh transform per page, and the viewport it would move is a plain field, not a container that mutates through such a reference | none | verified |
| `TOILE-IO-047` | `FRAME` | A page MUST NOT carry the board grid. | this spec section 3 | `ambre_toile::logic::state::presentation::pdf_tests::a_page_carries_no_grid` -- the page draws no grid line, where the same viewport walked for editing draws some | none | verified |
| `TOILE-IO-099` | `FRAME` | An export MUST NOT stall the edits on the board it reads. | this spec section 3; `ambre-spec-budgets.md section 1` | `ambre_logic::pass_tests::an_edit_and_a_remote_delta_land_mid_deck_export` -- the export records one page per pass and the loop comes back for it unasked. A local edit and a peer's delta of the same board each land between two pages, while the export still runs; `ambre_toile::logic::state::export::tests::a_deck_records_one_page_per_step` -- one page per step, and the steps record what one call records; ci-gate -- `scripts/instructions.py`, run by `just instructions` in the CI `instructions` job, holds each page of a deck of 50 slides, `deck_page` of `crates/ambre-toile/benches/instructions.rs`, and the whole pass of its request, `deck_request`, under the slice row of `ambre-spec-budgets.md section 1`. It holds the same pass for a deck of 200 slides, `deck_request_large`, under the count it reached: a request that reads each element again fails; `ambre_toile::logic::state::export::tests::the_request_lists_the_pictures_the_cache_holds` -- the cache of image elements follows a birth, a peer's snapshot, a peer's delete and an undo, and a picture no camera sees is not fetched. The step after an edit copies the board, and no ceiling holds it, section 6 | none | verified |
| `TOILE-IO-133` | `FRAME` | An export MUST write the deck as it stood at the request: an edit made while it runs MUST NOT reach the file. | this spec section 3 | `ambre_toile::logic::state::export::tests::an_edit_mid_export_reaches_the_board_and_no_page` -- a shape dropped on the second slide between two pages reaches the board, and the file equals the one recorded once the drop is undone; `ambre_toile::logic::state::export::tests::a_remote_delta_mid_export_reaches_the_board_and_no_page` -- a peer's shape merged between two pages reaches the board, and the file equals the one recorded before it; `ambre_toile::logic::state::import::tests::an_edit_while_the_files_are_fetched_reaches_no_page` -- a shape dropped while the stored file is owed reaches no page | none | verified |
| `TOILE-IO-134` | `POST` | An export MUST report its progress after every page but the last. | this spec section 3; `ambre-spec-interop.md` | `ambre_logic::pass_tests::an_edit_and_a_remote_delta_land_mid_deck_export` -- a deck of four slides answers three progress reports, then the file; `ambre_toile::logic::state::export::tests::a_deck_records_one_page_per_step` -- each step counts one page more against one total | none | verified |
| `TOILE-IO-135` | `POST` | An export asked while another runs on the same board MUST answer its own file, after the first one. | this spec section 3 | `ambre_logic::pass_tests::a_second_deck_export_answers_both_files` | none | verified |
| `TOILE-IO-136` | `FAIL` | An export whose board closes before the last page MUST answer no file. | this spec section 3 | `ambre_logic::pass_tests::a_board_closed_mid_deck_export_answers_no_file` -- the export leaves with the board, and the loop stops coming back for it | none | verified |
| `TOILE-IO-048` | `FAIL` | An export with no page MUST refuse and say so, rather than hand back an empty file. | this spec section 3 | `ambre_toile::logic::interop::pdf_export::tests::empty_pages_is_an_error` -- it asserts the `Empty` refusal on an empty page list; `ambre_toile::tests::chrome_ui::a_refused_export_says_why` -- the toast the refusal raises; `ambre_toile::logic::state::export::tests::an_empty_board_has_no_pdf_to_export` -- the board-level export answers the same `Empty` refusal on an empty board | none | verified |
| `TOILE-IO-198` | `POST` | The options dialog of the PDF export MUST state that the file holds one page per slide, in the order of the presentation. | this spec section 4; `CHROME-303` | `ambre_toile::ui::menu_bar::tests::the_pdf_options_state_the_pages_and_send_the_deck` -- the dialog asks no question, its note names one page per slide, and its command is the deck export | none | verified |

* **Budget.** the export of 50 slides under 3 s, and one page of it under the slice row, both rows of
  `ambre-spec-budgets.md section 1`.
* **Boundary.** the finished file reaches the browser and nothing else, on the shared export path
  (`ambre-spec-pdf-export.md`, `PDF-002`, `PDF-003`).
* **Verification.** 21 `verified`. What is counted here is the pagination, the clip and what a page
  shows; the shared rules and their coverage are `ambre-spec-pdf-export.md`. What holds is the walk
  that produces a file, and what a page shows: the clip, the pixels, the grid and the deck order.
  Each of these four is read off the page recorded on a test surface, which is the walk krilla
  writes.

---

## 2. WHAT EACH USER SEES

The shared scenario -- an export writes nothing, and two exports are the same bytes -- is
`ambre-spec-pdf-export.md section 2`. Toile's own turn on the deck:

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| reorders the deck | exports it | one order, converged | Bob's file follows Alice's order (`TOILE-IO-040`) | `logic::state::presentation::pdf_tests::the_pages_follow_the_playback_order` |
| deletes a frame that is a slide | exports the deck | the dead entry, still in the deck | a file with one page fewer (`TOILE-IO-041`), and a blank slide in playback | `logic::state::presentation::pdf_tests::dangling_frame_is_skipped` |
| exports a board with no deck | watches | nothing | one unclipped page framing the whole board (`TOILE-IO-043`, `TOILE-IO-044`) | `logic::state::presentation::pdf_tests::empty_deck_falls_back_to_one_page` |
---

## 3. MODEL

**Containers.** This feature owns none. It reads the deck order
(`ambre-spec-toile-schema.md section 3`) and the element geometry, and writes nothing.

**The page** (`ambre-toile`):

```rust
/// One page: the culled, z-ordered content derived at the page camera, the
/// camera that fits the slide into the page, and the frame's world rect to
/// clip to. `clip` is `None` for the single fallback page of an empty deck.
pub struct PdfPage {
    pub viewport: DisplayViewport,
    pub camera:   ViewportTransform,
    pub clip:     Option<Rect>,
}

/// Page dimensions, in points. The camera's pixel size equals these points
/// one for one, so the on-screen fit maps onto the page with no extra scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSize { pub width: PrintLength<Pt>, pub height: PrintLength<Pt> }
```

**Steps, when the pages are built** (the shared flow draws and assembles them,
`ambre-spec-pdf-export.md section 3`):

1. read the deck in playback order (`TOILE-IO-040`) and drop each entry whose frame is gone
   (`TOILE-IO-041`), one page for each entry that survives (`TOILE-IO-039`);
2. fit each frame's world rect into the page with the padding the on-screen glide uses;
3. derive the content at that camera, without touching the viewer's own camera (`TOILE-IO-046`);
4. fall back to one unclipped page framing the whole board when the deck is empty (`TOILE-IO-043`,
   `TOILE-IO-044`). Fall back to no page at all when the board is empty (`TOILE-IO-045`);
5. clip each page to its frame's rect (`TOILE-IO-042`), which is what keeps the neighbours off it
   (`TOILE-IO-030`);
6. refuse the export when the page list came back empty, rather than assemble a file with no page
   in it (`TOILE-IO-048`).

**Steps, when the pages are recorded.** The export is not the board's unfinished work: it reads the
board at the version of the request, and at no other. So a remote delta merges while it runs, and
`ARCH-031` does not land it first.

1. at the request, read the slides of the deck, every stored thumbnail, still encoded, and the
   version of the board. List the address of each image element the camera of a page sees, off the
   cache of image elements. No page is derived, and a board with no picture frames no page;
2. ask the Sync worker for the stored file of each address listed, one download per address,
   and record nothing until each answered. The Sync worker fetches the ciphertext and opens it. A
   page draws an opened file whole. A refused one, or one past the export cap, leaves the thumbnail
   and a line in the report (`TOILE-IO-100`). Then record the first page;
3. record one more page on each pass of the Logic thread, and serve the other messages between two
   pages (`TOILE-IO-099`). A pass frames and derives its own page alone. It reads the board while the board
   holds the version of the request. After an edit or a delta, during the downloads too, the next
   pass copies the board at that version. Every later page reads the copy (`TOILE-IO-133`). A page
   decodes each thumbnail it is the first to draw;
4. after each page short of the end, report how many pages are recorded against the total
   (`TOILE-IO-134`);
5. with the last page, hand the recorded pages to the PDF module on the converter thread, and
   answer the file once it is written (`ARCH-124`);
6. a second request on the same board gives up the downloads still owed, records the rest of the
   first export at once, then starts (`TOILE-IO-135`). A board that closes takes its export along
   (`TOILE-IO-136`).

The recorded pages are a draw list, which names no writer. A sink other than the PDF module takes the
same steps unchanged.

**The clip is load-bearing.** The camera fits a frame by the tighter of the two axes, which leaves
slack on the other one. Without the clip that slack pulls a neighbouring frame's content onto the
page.

**One walk serves the screen and the page.** The export drives the same content walk as the screen, against
the PDF surface instead of the GPU one. So a shape, a stroke and a glyph are placed by the same code in both.
The board grid is dropped, as it is in presentation mode (`TOILE-IO-047`). **Code:**

* `crates/ambre-toile/src/logic/state/presentation.rs` -- `pdf_pages`, the page per slide;
* `logic/interop/pdf_export.rs` -- the page loop, the clip, the recording one page per step, and the
  assembly;
* `crates/ambre-logic/src/deck_export.rs` -- the recording held beside the board, one page per pass;
* `crates/ambre-pdf/src/lib.rs` -- the shared PDF surface (`ambre-spec-pdf-export.md`).

---

## 4. SURFACE

One row of the Export submenu, `PDF (.pdf)...`, beside the SVG one
(`features/ambre-spec-toile-import-export.md section 4`). No chord: the gesture is rare and the
menu is where a user looks for a file. The deck decides each page, so the options dialog asks no
question: it states the pages the file holds, and Export writes it.

| Trigger | What must happen |
|---|---|
| `PDF (.pdf)...`, in the Export submenu | the options dialog states what the file holds (`TOILE-IO-198`, `CHROME-303`) |
| Export, in the options dialog | the Logic thread builds the pages, records one per pass, and assembles the file (`TOILE-IO-029`, `TOILE-IO-099`) |

| Event | What must happen |
|---|---|
| each page short of the end | a progress report, the same one an import answers (`TOILE-IO-134`) |
| the answer | the UI thread hands the bytes to the browser as `deck.pdf`, a name `DOCFILE-019` and `DOCFILE-020` hold; no board state changes (`PDF-016`, `PDF-014`, `TOILE-IO-046`) |
| an export with no page, or a session whose fonts have not landed | a notice says which, rather than a file that never arrives (`TOILE-IO-048`) |

**The handler sits on the Logic thread, not in the board.** Every other board command is answered by
`ToileState`; this one is not. The glyphs need the base font faces, which the Main thread fetches at boot.
They are seeded into the Logic thread's own `export_cx`, a resource beside the documents rather than inside
one. So the dispatcher intercepts the PDF export before the document lookup. It borrows the board and the
faces apart, and answers on the same queue as any other command; the board stays read-only through it
(`TOILE-IO-046`).

The recording the request starts waits beside the board, on the Logic thread, until its last page.

**A build without the writer still answers.** `krilla` is compiled behind a feature, and the launcher is the
build that enables it. A build that does not gets the same event carrying the reason instead of the bytes. The
surface never depends on which build it is talking to.

---

## 5. REJECTED ALTERNATIVES

The shared decisions -- the page drawn by the screen's own walk, the export in the Logic thread, the
pure-vector file -- are `ambre-spec-pdf-export.md section 5`. Toile's own:

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A page is one slide, clipped to its frame | one page per board, or a page unclipped | the audience sees a frame, so the page must show a frame. The camera cannot fit both axes exactly, so without the clip the slack on the looser axis pulls a neighbouring frame onto the page |
| An empty deck exports the whole board | refusing to export, or writing an empty file | a user with no deck still wants a file, and the board's own bounds are the only frame available |
| The transition is not exported | rendering the intermediate frames as pages | a page is static, so an animation between two slides has no representation on one. Writing the frames out turns a two-slide deck into a thick document nobody asked for |
| The pages are recorded one per pass of the Logic thread | a worker of its own for the walk | the walk needs the base faces and the derived pages, both on the Logic thread already. The imports and the Prose export run in slices on that thread, so one pattern serves all three. The write moves to the converter thread with the other conversions (`ambre-roadmap.md`, `Every conversion runs off the Logic thread`) |
| The export reads the board at the version of the request | an edit lands the export first, as in Prose (`PROSE-IO-100`) | the edit then waits for the rest of the export, which is the stall this export removes |
| Each page is derived at its own step, from the version of the request | every page derived at the request | the pass of the request then derives the deck: 9 248 839 instructions for 50 slides on 2026-11-15, about 2.9 times the slice row of `ambre-spec-budgets.md section 1` |
| The request lists the pictures off the image elements the camera of each page sees | the pictures read off the derived pages | the downloads come before the first page, so the request would derive every page again |
| The request lists the pictures off a cache of the image elements | each element the cameras see, read at the request | the request then grows with the deck: 2 971 844 instructions for 50 slides on 2026-11-17, about 800 000 of them for the list. The cache holds the few image elements, and a birth alone writes an address |
| Each page is framed at its own step | the frame of every page read at the request | each frame costs about 7 600 instructions, so 200 slides spent 1 531 234 of them in the request on 2026-11-17. The step reads its frame from the board at the version of the request, like its content |
| The board is copied only once it changed | a copy of the board taken at each request | the copy is the dearest step of the export, section 6, and most exports see no edit. The version of the board costs nothing to keep |
| The board is copied only once it changed | each page derived from the live board | an edit made between two pages would reach the later pages alone, so one file would show two states of the deck |
| `krilla` is compiled behind a feature | linking it unconditionally | the writer is large and only the Logic thread needs it. The saving is real for every build that is not the launcher -- the workspace test run, the server, a host tool -- and not for the client: the launcher enables the feature, so the shipped bundle carries the writer either way (`ambre-spec-budgets.md section 5`). Making the client pay only on the first export needs a separate wasm chunk, which no build step produces -- section 6 |

---

## 6. NOT BUILT, AND NOT YET RULED

The shared gaps are in `ambre-spec-pdf-export.md section 6`. Toile's own:

* **The PNG export stays at thumbnail resolution** (`TOILE-IO-100`). Its raster draws no stored
  file, so it fetches none.
* **The step after an edit copies the whole board** (`TOILE-IO-099`). The copy forks the document
  at the version of the request and builds every cache again. On 2026-11-17, `deck_freeze` of
  `crates/ambre-toile/benches/instructions.rs` under `callgrind` counted 58 430 104 instructions for
  the 50-slide deck. That is about 18 times the slice row, once per export that an edit meets. No
  ceiling holds the step.

  On 2026-11-15 the fork took about 32 000 000 of them, and the undo history of the copy about
  17 500 000. The copy never uses that history.
* **The pass of the request still grows with the board** (`TOILE-IO-099`). It reads no element
  to list its pictures, and frames no page beyond the first. On 2026-11-17, `scripts/instructions.py`
  counted 1 516 899 instructions for `deck_request` and 1 714 580 for `deck_request_large`, 200
  slides. The rest grows by about 1 300 instructions per slide. The walk of the first page reads
  every entry of the paint order, and the request reads the slide list whole. A board that holds a
  picture still frames every slide at the request, to test each picture against each camera.
* **The write of the file runs in one job** (`ambre-spec-budgets.md section 1`). The PDF module
  writes every recorded page in one call: 7.8 ms for 50 slides on the same host and day. The call
  runs on the converter thread (`ARCH-124`), so the Logic thread never waits for it, and no row
  bounds its own length.
* **The feature gate no longer shrinks the client** (`ambre-spec-budgets.md section 5`). The launcher enables
  it, so every user downloads the writer whether or not they ever export. The lazy-loading the budget
  prescribes for Prose's interop wants the same treatment here. It is not a Cargo feature that delivers it:
  the build produces one wasm artifact per instance. Deferring the writer needs a second artifact fetched on
  the first export, which no build step produces.
* **A page count is claimed in a comment and asserted nowhere** (`TOILE-IO-039`). The multi-page test says "a
  page count of N produces N pages", then asserts the `%PDF` header alone. A writer that emitted one page for
  three would pass it. The count that does hold comes from the page builder, one layer earlier, where two
  slides are asserted to yield two pages. Nothing joins the two ends: no test hands the builder's pages to the
  assembler and counts what comes out.
* **A byte length is not a content walk** (`TOILE-IO-038`). The single-page test asserts a file
  longer than 400 bytes and its comment reads that as proof the rect reached the surface. A PDF
  carrying one empty page clears that length on its structure alone, so the assertion separates
  nothing and holds no row.
* **Speaker notes reach no page.** The corpus offered them as page annotations. Nothing writes an
  annotation, and the notes exist on the deck already.
