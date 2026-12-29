# AMBRE -- FEATURE: THE CLIPBOARD

**Type:** Horizontal (framework)
**Applications:** Prose, Trame, Toile

> Copy, cut and paste, the same way in every editor. What crosses to another application is
> readable text; what comes back into Ambre keeps everything the user copied.

Three editors copy three different things: a cell range, a set of shapes, a run of formatted
text. The path they travel is one. This document owns that path; each application owns what
it puts in the payload.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `UI-THREAD`, shared with
`ambre-spec-ui.md`, `ambre-spec-commands.md` and `ambre-spec-design-tokens.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `UI-THREAD-006` | `INV` | The clipboard MUST carry a `text/plain` mirror plus one app-agnostic private type. | this spec section 2 | `ambre_app::host::tests::the_asynchronous_item_carries_everything_the_copy_published` -- the written item, read back, holds the mirror and the private type | none | verified |
| `UI-THREAD-043` | `INV` | An application MUST NOT define a clipboard type of its own. | this spec section 2, the six names | `ambre_bus::clipboard_tests::only_the_launcher_names_a_clipboard_type` -- the code of every crate is scanned, and a private type spelled outside the launcher fails it | none | verified |
| `UI-THREAD-053` | `INV` | Every view MUST choose between the copy it kept and what the browser read through one shared rule, and a plain paste MUST take the read. | this spec section 2, the ladder | `ambre_bus::clipboard_tests::a_paste_takes_the_kept_copy_only_on_the_token`; structural -- `ClipboardBlob::source` is the one site, and Trame, Toile and Prose each call it | none | verified |
| `UI-THREAD-024` | `INV` | Every paste affordance MUST reach the view through one path, whatever the gesture that raised it. | this spec section 3 | `ambre_app::host::pipe::tests::a_paste_event_and_the_paste_button_end_in_one_call` -- a raised `paste` event and a button press each end in the host's one paste call | none | verified |
| `UI-THREAD-025` | `INV` | The host MUST NOT name an application on a clipboard path: it MUST address the active view. | this spec section 2 | `ambre_app::host::pipe::tests::a_paste_event_and_the_paste_button_end_in_one_call` -- both paths reach a host that names no application. Structural: `pipe::wire_pipe` and `pipe::button_paste` take any `PipeHost`, so no application type is in reach | none | verified |

### 1.2 Copy or cut the selection

The payload does not exist when the key fires, so the copy is two writes: one on the event, one a
frame later. What a cut deletes, and when, is each application's own policy.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `UI-THREAD-010` | `POST` | A copy MUST be built by the Logic thread from the whole document, never culled to what the viewport holds. | this spec section 2 | `ambre_trame::logic::tests::group7::copy_range_covers_the_full_selection_not_a_viewport` -- Trame's half. `ambre_toile::ui::view::driver::view_tests::a_copy_names_the_whole_selection_and_sends_nothing_else` -- Toile's half, an id past the viewport included. `ambre_app::shell::toile_files::the_copy_and_the_cut_events_take_the_shape_selected` -- from the copy event of the browser | none | verified |
| `UI-THREAD-008` | `POST` | A deferred copy MUST prevent the browser default, so an empty write never clobbers what the clipboard already holds. | this spec section 2 | `ambre_app::host::pipe::tests::a_deferred_copy_writes_the_token_alone_and_prevents_the_default` -- a raised `copy` event ends prevented, with no `text/plain` written | none | verified |
| `UI-THREAD-080` | `POST` | A deferred copy MUST write an ownership token of 128 bits from a secure source, drawn for that copy alone. | this spec section 2; `UI-THREAD-007` | `ambre_app::host::pipe::tests::a_deferred_copy_writes_the_token_alone_and_prevents_the_default` -- the token written is the one the host keeps, it holds 32 hex digits, and a second copy writes another | none | verified |
| `UI-THREAD-009` | `POST` | The clipboard write MUST happen inside the user activation window the copy opened. | this spec section 2 | `ambre_belt::trame::tests::a_deferred_copy_writes_inside_the_activation_window` -- a trusted `Ctrl+C` copies a range, the page reads the activation where it calls the write, and the clipboard then holds the private type and the token, or on Firefox the mirror; `::a_copy_held_past_the_activation_window_writes_outside_it` -- the control: the Logic thread held past the window, the same reading says the window lapsed | none | verified |
| `UI-THREAD-023` | `POST` | Where the browser accepts the `web ` types, the asynchronous write MUST publish everything the copy event published, so it never removes what the copy established. | this spec section 2 | `ambre_app::host::tests::the_asynchronous_item_carries_everything_the_copy_published` -- the item, read back, holds the mirror, the prefixed private type and the ownership token | none | verified |
| `UI-THREAD-044` | `FRAME` | A copy MUST NOT change the document. | this spec section 2, the opening of the model; derived | Trame `ambre_trame::logic::tests::group7::copy_range_covers_the_full_selection_not_a_viewport` -- it asserts the outcome carries no delta; Prose `ambre_prose::ui::input_tests::a_copy_leaves_the_document_unchanged` -- the text reads back unchanged; Toile `ambre_toile::ui::view::driver::view_tests::a_copy_names_the_whole_selection_and_sends_nothing_else` -- the copy request goes alone, and the Logic thread answers it for display only | none | verified |
| `UI-THREAD-045` | `FAIL` | A cut whose copy fails MUST delete nothing. | this spec section 2, cut is each application's own policy | `ambre_toile::ui::view::driver::view_tests::a_cut_whose_copy_went_nowhere_deletes_nothing`; `ambre_trame::ui::view::view_tests::a_cut_whose_copy_went_nowhere_arms_nothing`; `ambre_prose::ui::input_tests::a_refused_copy_deletes_nothing` -- each drives a copy the channel refuses, and no delete follows | none | verified |

### 1.3 Paste

Four rungs of fidelity, in one order. The first that can answer does.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `UI-THREAD-007` | `POST` | A paste MUST decide same-tab full fidelity on the ownership token the copy wrote, never by comparing the `text/plain` mirror. | this spec section 2 | `ambre_bus::clipboard_tests::a_paste_takes_the_kept_copy_only_on_the_token` -- the same text without the token serves the read; `::an_empty_token_never_matches` -- an empty read and an empty HTML comment build no token, so neither matches | none | verified |
| `UI-THREAD-081` | `FAIL` | A private payload that would decode past the clipboard bound MUST decode to nothing. | this spec section 2; `ambre-spec-budgets.md section 6` | `ambre_app::host::tests::a_private_payload_past_the_bound_decodes_to_nothing` -- a text one block past the bound reads as no payload, and a payload at the bound decodes whole | none | verified |
| `UI-THREAD-082` | `FAIL` | A board paste of more items than one import creates at most MUST be refused whole. | this spec section 2; `UI-THREAD-081` | `ambre_toile::logic::state::clipboard::tests::a_paste_past_the_import_count_is_refused_whole` -- one item past the count writes nothing and names the refusal, and two items land | none | verified |
| `UI-THREAD-054` | `POST` | A paste of a copy that another Ambre tab wrote MUST read the clipboard back, so the private bytes of that copy still serve it. | this spec section 2 | `ambre_app::host::pipe::tests::a_paste_of_another_tabs_copy_reads_the_clipboard_back` -- the event carries the mark of another tab, and the paste takes the private bytes the read answers. The event serves the copy of another program at once | none | verified |
| `UI-THREAD-092` | `POST` | The files of a paste MUST reach the view that attaches files. A text of the user beside them MUST win, and the names of the files are no such text. A plain paste MUST keep the text alone. | this spec section 2; `features/ambre-spec-murmure-attachments.md`, `MURMURE-926` | `ambre_app::host::pipe::tests::the_files_of_a_paste_reach_a_composer_that_attaches_them` -- a screenshot, a copied image and several files go to the view, the names a file manager writes are passed over, and a text beside a picture lands alone | none | verified |
| `UI-THREAD-083` | `POST` | A paste MUST land where the view stood when the user asked for it, whatever the user does while the browser reads the clipboard. | this spec section 2 | `ambre_app::host::pipe::tests::a_paste_of_this_tabs_copy_lands_inside_the_event`; `::a_held_paste_lands_once_whichever_comes_first`; `::a_paste_into_an_open_editor_never_waits_for_a_read`; `ambre_app::host::paste::tests::an_input_that_moves_the_caret_lands_a_held_paste_first`; `ambre_belt::trame_grid::tests::a_paste_lands_where_it_was_pressed`; `::a_paste_of_another_tabs_copy_lands_where_it_was_pressed` -- browser tier: the read is held for one second, and the cursor leaves the cell at once | none | verified |
| `UI-THREAD-084` | `FAIL` | A paste raised before the Logic thread answered this tab's last copy MUST insert nothing, and MUST tell the user. | this spec section 2 | `ambre_app::host::pipe::tests::a_paste_before_the_copy_is_answered_is_refused_aloud`; `ambre_belt::trame_grid::tests::a_paste_before_the_copy_is_ready_says_so` -- browser tier: the Logic thread is paused after a second copy, and the paste raises a toast in place of the first copy; `ambre_prose::ui::input_tests::a_refused_copy_is_not_taken` -- a copy that never left awaits no answer | none | verified |
| `UI-THREAD-086` | `POST` | The answer to a copy MUST reach the view that asked for it, even when that view shows another document by then. | this spec section 2 | `ambre_app::host::prose::view::tests::a_copy_answered_after_a_document_switch_is_kept`; structural -- Trame and Toile take every event of their queue, whatever document it names | none | verified |
| `UI-THREAD-087` | `POST` | The answer to a copy MUST settle the copy that asked for it and no other. An answer that never comes MUST NOT hold back the next copy. | this spec section 2 | `ambre_bus::clipboard_tests::an_answer_settles_the_last_copy_alone`; `ambre_app::host::prose::view::tests::the_answer_to_an_earlier_copy_does_not_end_the_wait` -- two copies, and the first answer leaves the host refusing a paste; `ambre_trame::ui::view::view_tests::the_grid_keeps_the_answer_to_its_last_copy_alone`; `ambre_toile::ui::view::driver::view_tests::the_board_keeps_the_answer_to_its_last_copy_alone` | none | verified |
| `UI-THREAD-088` | `POST` | A later answer to a copy MUST reach the system clipboard, under the same token, only if the page saw no other copy or cut and kept the focus since its last write. | this spec section 2; `UI-THREAD-007`; `UI-THREAD-087` | `ambre_app::host::prose::view::tests::a_late_answer_never_overwrites_a_newer_copy` -- a copy or a cut in a field, a window that lost the focus, or came back, and a paste in this tab takes the later answer in each case; `ambre_bus::clipboard_tests::a_second_answer_says_it_completes_the_first` | none | verified |
| `UI-THREAD-089` | `FAIL` | A later answer whose write is refused MUST NOT be written without its private bytes, and MUST tell the user nothing. | this spec section 2; `UI-THREAD-055` | `ambre_app::host::tests::a_refused_completion_leaves_the_first_answer_whole` -- one attempt where the write is refused, none where the item is; structural -- the write drops its outcome, and no path of it raises a notice | none | verified |
| `UI-THREAD-095` | `POST` | A copy whose picture is still to draw MUST start the clipboard write inside the gesture. It MUST take the bytes of its own copy alone, and a write that fails MUST be said. | this spec section 2; `CHART-048` | `ambre_app::host::copied_picture::tests::the_write_starts_before_the_picture_exists`; `ambre_app::host::copied_picture::tests::a_copy_that_fails_says_why_once`; `ambre_toile::logic::state::chart_picture::tests::a_chart_that_is_gone_leaves_no_picture`; `ambre_belt::toile::tests::charts::a_chart_of_the_board_leaves_as_a_picture`; `ambre_trame::ui::view::view_tests::floating::copy_as_a_picture_opens_the_clipboard_at_once` -- a late copy of cells never covers the picture; `ambre_belt::trame_grid::tests::charts::a_chart_leaves_as_a_picture` -- browser tier | none | verified |
| `UI-THREAD-085` | `FAIL` | A paste whose clipboard read is refused MUST insert what the event carried, and MUST tell the user when that is nothing. | this spec section 2 | `ambre_app::host::pipe::tests::a_refused_read_pastes_what_the_event_carried_or_says_so`; `ambre_app::host::paste::tests::a_held_paste_with_nothing_to_insert_is_refused_when_its_document_leaves` | none | verified |
| `UI-THREAD-090` | `POST` | A paste of a picture file with no text beside it but its own name MUST reach the view as an HTML that holds the file. | this spec section 2; `PROSE-UI-226` | `ambre_app::host::pipe::tests::a_picture_alone_on_the_clipboard_pastes_as_a_page` -- a picture beside a text is not read, one beside its own name is, and a view that holds no picture takes the name; `ambre_app::host::picture::tests::the_first_stored_picture_becomes_a_page`; `ambre_app::host::tests::the_paste_button_reads_a_picture_alone`; `ambre_belt::prose::tests::a_pasted_page_and_a_screenshot_land_their_pictures` -- browser tier | none | verified |
| `UI-THREAD-091` | `POST` | An HTML that names a file on the disk MUST reach the view with the RTF of the same copy, where the browser gives it. | this spec section 2; `PROSE-UI-542` | `ambre_app::host::picture::tests::the_rtf_goes_with_the_files_the_html_names` -- no text of the RTF closes the element that holds it | none | verified |
| `UI-THREAD-055` | `POST` | Where the browser refuses the `web ` types, the asynchronous write MUST still publish the mirror and the HTML. | this spec section 2 | `ambre_app::host::tests::a_browser_refusing_the_web_types_still_gets_the_mirror_and_the_html` -- a constructor refusing the `web ` types gets a second item with the mirror and the marked HTML; `ambre_app::host::tests::a_write_refusing_the_web_types_still_publishes_the_mirror_and_the_html` -- a write refusing them, as Firefox 153 ESR does, is followed by a write of that second item; `ambre_belt::trame::tests::a_deferred_copy_writes_inside_the_activation_window` -- browser tier, Firefox: the mirror and the HTML land; `ambre_belt::prose::tests::the_token_reads_back_from_the_html_firefox_hands_back` -- browser tier, Firefox: the marked HTML lands | none | verified |
| `UI-THREAD-057` | `POST` | Every deferred copy MUST carry its ownership token in the HTML it publishes, and the token MUST read back from it. | this spec section 2 | `ambre_app::host::tests::the_asynchronous_item_carries_everything_the_copy_published`; `::a_copy_without_html_still_carries_its_token_in_the_html` -- the published HTML holds the token, with the `web ` types and without them; `ambre_bus::clipboard_tests::the_token_reads_back_from_the_marked_html` -- the token's round trip, through the HTML as Firefox 156 hands it back; `ambre_belt::prose::tests::the_token_reads_back_from_the_html_firefox_hands_back` -- browser tier, Firefox: a trusted copy and paste, and the paste event's HTML holds the token the copy event wrote | none | verified |
| `UI-THREAD-056` | `POST` | Where the browser refuses the `web ` types, a same-tab Toile paste MUST still reach rung 2. | this spec section 2 | not built | unbuilt -- lands with the `A same-tab paste on a browser refusing the web types` Story (`ambre-roadmap.md` E9). A Toile copy now publishes the token in an HTML comment (`UI-THREAD-057`). No run on Firefox shows that the comment reads back there | unimplemented |
| `UI-THREAD-061` | `POST` | Where the browser refuses the `web ` types, a same-tab Trame paste MUST still reach rung 2. | this spec section 2 | `ambre_belt::trame_grid::tests::a_copied_range_pastes_with_its_formula_shifted` -- browser tier, Firefox: rung 3 is refused and rung 4 keeps the formula unshifted, so only rung 2 shifts it; `ambre_trame::ui::view::view_tests::a_copy_hands_the_host_an_html_table` -- the HTML the token rides in | none | verified |
| `UI-THREAD-022` | `POST` | A paste MUST take the fidelity ladder in one order, first match wins. | this spec section 2 | `ambre_toile::ui::view::driver::view_tests::a_paste_takes_the_highest_rung_it_can_serve`; `ambre_trame::ui::view::view_tests::a_paste_takes_the_highest_rung_it_can_serve` -- each offers two rungs at once and reads which one answered | none | verified |
| `UI-THREAD-046` | `POST` | A paste MUST NOT skip a rung it can serve. | this spec section 2, the ladder | `ambre_toile::ui::view::driver::view_tests::a_paste_takes_the_highest_rung_it_can_serve`; `ambre_trame::ui::view::view_tests::a_paste_takes_the_highest_rung_it_can_serve` -- rungs 2 to 4. `ambre_toile::ui::view::driver::view_tests::a_paste_into_an_open_editor_inserts_the_text`; `ambre_trame::ui::view::view_tests::a_paste_into_an_open_editor_inserts_the_text` -- rung 1 | none | verified |
| `UI-THREAD-047` | `FRAME` | A paste MUST NOT change what the clipboard holds. | derived | `ambre_app::host::pipe::tests::a_paste_writes_nothing_to_the_clipboard` -- the host half. `ambre_toile::ui::view::driver::view_tests::a_paste_writes_nothing_back`; `ambre_trame::ui::view::view_tests::a_paste_writes_nothing_back` -- a paste leaves no blob for the host to write | none | verified |

* **Budget.** none: a copy serializes the selection once and a paste inserts it once, and
  `ambre-spec-budgets.md` budgets no clipboard operation. A very large payload costs section 5.
* **Boundary.** the payload leaves the client, in plaintext, by the user's own gesture. That is
  outside the sealed path of `ambre-spec-zero-knowledge.md` and it is the only outbound
  surface the UI thread has besides the font fetch (`UI-THREAD-004`). Nothing here reaches the
  relay, holds a key or opens a socket.
* **Verification.** 33 `verified`, 1 `unimplemented`. The wasm tier raises real clipboard events and
  reads the written item back; the host tier drives each view's ladder. The browser tier holds the
  activation window, and on Firefox the token in the HTML. The unbuilt row is rung 2 without the
  `web ` types for Toile, which no run on Firefox has shown.
---

## 2. MODEL

**CRDT containers.** none. A copy reads the document and a paste writes it through the ordinary
commands of the application; nothing about the clipboard is persisted or shared.

**The transport.** One shape crosses the seam between the host and the active view, and the same
shape is serialized onto the operating system clipboard.

```rust
/// `text` is the plain-text mirror every other application can read; `ambre` is
/// the active application's own bytes, opaque to the host. `html` is the formatted half
/// other editors read and write; each of the three fills it. `form` is `Plain` when the
/// user asked for the plain text alone, and a view then ignores every richer half.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipboardBlob {
    pub text: String,
    pub html: Option<String>,
    pub ambre: Option<ClipboardBytes>,
    pub form: PasteForm,
}
```

**The names on the clipboard.** The host owns each one, and an application names none
(`UI-THREAD-006`).

| Name | Written by | Carries |
|---|---|---|
| `text/plain` | both writes | the mirror, for a paste into another application |
| `text/html` | both writes, when the application built it | the formatted half, for a paste into a word processor or a mail client |
| `application/x-ambre` | the synchronous copy event | the application's bytes, base64 |
| `web application/x-ambre` | the asynchronous write | the same bytes, under the prefix that API demands |
| `application/x-ambre-token` | the synchronous copy event | one random value per page load, proving a same-tab copy |
| `web application/x-ambre-token` | the asynchronous write | the same token, under the prefix that API demands |
| `image/png`, a PNG or JPEG file | another program, or the copy of a chart as a picture | a picture alone, a screenshot for example |
| `text/rtf` | another program, Word for example | the pictures that its HTML names on the disk |

**A copy, in steps.** The payload does not exist when the key fires, which is what forces the two
writes.

1. the browser raises `copy` or `cut` on the transparent input, and the host asks the active view
   for an outcome;
2. `Text` means an inline text selection the view already holds: the host writes it now and
   prevents the default.
   `Rich` is the same selection with its HTML and its private bytes, all written on the event;
3. `Deferred` means the view sent the authoritative command to the Logic thread. The host writes
   the ownership token, prevents the default and writes nothing else (`UI-THREAD-008`);
4. `Nothing` means no selection: the browser default proceeds;
5. the Logic thread builds the payload from the whole document (`UI-THREAD-010`) and answers;
6. the view drains the answer, keeps it in memory and hands the blob to the host. The command
   carries a ticket and the answer echoes it, so the view drops the answer to an earlier copy
   (`UI-THREAD-087`);
7. the host writes the mirror, the prefixed private type and the ownership token
   asynchronously, one frame later, still inside the activation window
   (`UI-THREAD-009`). Where the write lands it replaces the whole clipboard. The private bytes
   then exist only under a `web ` type, which a `paste` event cannot see. The token also rides in
   a comment of the HTML, which the event does see (`UI-THREAD-057`). A browser that refuses the
   `web ` types gets the mirror and that HTML alone (`UI-THREAD-055`).
   A Trame copy writes HTML, so its same-tab paste keeps rung 2 there (`UI-THREAD-061`).

**A copy answered twice.** The copy of a Prose picture is answered once more when its file is fetched,
long after the gesture. The view keeps the later answer, and a paste in this tab takes it. The
clipboard takes it only if it still holds the first one (`UI-THREAD-088`).

The host tells that from
the events of the page, and never reads the clipboard, which may ask for a permission. Another
program may have copied while the window was out of focus, so a lost focus ends the claim. A refused
write is not tried again without the private bytes: the first answer would lose its own
(`UI-THREAD-089`).

**A copy as a picture.** The pixels of a chart come from the converter thread, maybe after the browser
closed the gesture. So the host starts the write at once, over a promise of the PNG, and the answer of
the view settles it (`UI-THREAD-095`). The write takes the place of the copy before it, so the token and
the kept copy no longer answer a paste. A picture nobody could draw refuses the promise, and the
clipboard keeps what it held.

**A paste, in steps.** The ladder is one order and the first rung that can answer does
(`UI-THREAD-022`).

| Rung | Serves | Condition |
|---|---|---|
| 1 | the plain text, to the caret | an inline edit session is open |
| 2 | this tab's in-memory payload, at full fidelity | the ownership token is still on the clipboard |
| 3 | the decoded private payload | the clipboard carries the application's bytes |
| 4 | the plain-text mirror, parsed by the application | anything else |

**A paste is served inside its event, with one exception.** The view inserts at its own caret, so
a paste that waits lands wherever the caret went meanwhile. The event tells the host whose copy it
holds:

| The event carries | Served by |
|---|---|
| this tab's token, beside the copy event's formats or in the HTML | the copy the view kept, at once |
| no token | the formats of the event, at once: another program writes no `web ` type |
| the token of another Ambre tab | the asynchronous read, for the private bytes (`UI-THREAD-054`) |

The host holds the paste of the last line until the read answers. A key, a press, a character or a
composition lands it first, from the formats the event carried (`UI-THREAD-083`). Such a paste
loses the private bytes. A drawing has no other format, so its paste waits for the read. An open
editor takes the text alone, so it never waits.

**A picture on the clipboard.** The transport has no field for it. The host writes the file in a
`data:` address of an HTML, and the view reads a page (`UI-THREAD-090`). Prose and Toile take it,
and Trame leaves it, since its grid holds none (`TOILE-356`).

The read of the file is asynchronous, so the host holds that paste too, and an input during the read
does not land it. A text beside the picture wins, since a sheet puts an image of the range beside
its cells. The name of the file is no such text.

A Word copy names each picture by an address on the disk, which no page may read. Its RTF holds the
bytes, so the host puts the RTF before the HTML (`UI-THREAD-091`).

**A copy that is never answered.** The Logic thread drops a copy asked of a document it has not
opened yet. The clipboard then holds the token alone, and there is nothing to paste. The view
still keeps the copy before it, so serving that one would insert the wrong content. Each paste is
refused aloud until the user copies again, here or in another program, and the message says so
(`UI-THREAD-084`).

**The files of a paste.** Only a message composer attaches files. A screenshot, a copied image and
files copied in a file manager reach it as files (`UI-THREAD-092`). A sheet puts a picture of the
range beside its cells, so a text beside the files wins. A file manager may write the names of the
files as text. Each line that names one of them, or a `file:` address, is no text of the user.

**Why a token and not a text match.** Rung 2 exists for the case where the asynchronous write was
refused. Two tabs holding the same text are exactly that case. A text comparison
reports them as one copy, so the question is answered by a value only this page could have written
(`UI-THREAD-007`).

**Cut is each application's own policy.** Toile deletes right after the copy command; Trame keeps
its marching ants and clears the source when the paste lands. What is shared is the order: the copy
is asked for first, and a failed copy deletes nothing (`UI-THREAD-045`).

**Code.**

* `crates/ambre-app/src/host/pipe.rs` -- the three event listeners, the button's paste, the token
  and `own_copy`;
* `crates/ambre-app/src/host/paste.rs` -- the pastes whose read is under way, and the refusals;
* `crates/ambre-app/src/host/picture.rs` -- the pictures a paste reads beside its text;
* `crates/ambre-app/src/host/clipboard.rs` -- the type names, the base64 codec, the asynchronous write;
* `crates/ambre-app/src/host/frame.rs` -- the one-frame-later mirror, driven from the render loop;
* `crates/ambre-app/src/platform/browser.rs` -- the toolbar button's second path (`UI-THREAD-024`).

---

## 3. SURFACE

| Trigger | Behaviour |
|---|---|
| the copy and cut chords | ride the native events; they are not decoded as chords (`ambre-spec-text-input.md`, `CHROME-021`) |
| the paste chord | rides the native event, and the view walks the ladder |
| the legacy chords | mapped to the same three intents (`ambre-spec-commands.md`, `UI-THREAD-011`) |
| a Copy, Cut or Paste entry in a menu or a toolbar | the same three intents, through a command |
| a paste while an inline edit is open | the text goes to the caret, whatever else the clipboard holds |

The user sees nothing of the two writes. What they see is whether pasting back into Ambre keeps
what they copied, and whether pasting into another application yields readable text.

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The payload is built by the Logic thread | building the payload from the view's cache | it is culled by construction: the UI thread holds one viewport, so a payload built there truncates at the edge of what was scrolled, and the loss is invisible until the paste. The document lives on the Logic thread, and asking costs one round trip |
| The write happens one frame later | preparing a payload ahead of every copy | it pays for every copy that is never pasted, and the payload does not exist when the key fires anyway |
| The write happens one frame later | handing the clipboard item a promise it resolves later | it pays the same cost on every copy, for a window the asynchronous API already grants: the activation the key opened lasts longer than the one frame the payload needs |
| A paste lands before the input that follows it | holding each input until the clipboard read answers | the browser may ask the user for the permission first, and the keyboard would be dead until the user answers |
| A paste lands before the input that follows it | sending the place of the paste along with the read | each application would name its own place, and text typed meanwhile moves that place in a page |
| Same-tab fidelity is decided by a written token | comparing the plain-text mirror | it calls two tabs holding the same text one copy. A written token answers the exact question -- is this clipboard still ours -- with a value no other page can produce, where every cheaper answer is a guess about content |
| One private type, owned by the host | a private type per application, declared in the application crate | it multiplies the names on the clipboard by the number of applications, and every reader then has to know them all. One name plus opaque bytes leaves the shape to whoever wrote it |
| Three per-application clipboard documents stand beside this one | one clipboard document for the suite, with the three payloads as sections of it | the path is one and the payload is not: a cell range, an identity-free drawing and a run of formatted text are three designs with three sets of tests. Collapsing them into rows here would report three implementation states as one, which is what the ledger exists to prevent. Only a row that names no mechanism of its own is withdrawn, and one was -- `TRAME-UI-066`, a verbatim copy of `UI-THREAD-009` |
| The mirror is what crosses to other applications, and it may be empty | a shared interchange format every application must encode into on every copy | a drawing has no honest text form, so Toile would be encoding something wrong rather than writing nothing. A structured interchange above the three payloads is the `Cross-app rich paste` Story (`ambre-roadmap.md` POST-V1), not this |

---

## 5. NOT BUILT, AND NOT YET RULED

* **No tier drives a clipboard event.** The wasm tier mounts components in a document and never
  raises `copy`, `cut` or `paste`. The host half of every row here is held by reading it.
* **The Paste entry of a menu reads the clipboard after the click.** No event carries the formats
  there, so its paste lands where the caret stands once the read answers.
* **Nothing caps a copy.** A copy of a whole document builds it twice in memory, once as text
  and once as bytes. No rule says what happens when the clipboard refuses it. A paste is capped.
  The bytes of the private type stop at the clipboard bound (`UI-THREAD-081`). A board paste stops
  at the count of one import (`UI-THREAD-082`).
* **Any page can write the private type.** A browser hands a page the clipboard types another page
  wrote, so the bytes of rung 3 can come from a stranger. No token proves where they came from: a
  second tab of Ambre writes the same type, and rung 3 exists for that tab. Each application
  therefore reads the bytes as foreign input, under the checks of a typed command. Prose checks
  each mark, link and family, and Toile drops a key its schema does not name.
* **A pasted formula runs.** A pasted text that
  opens on `=` becomes a formula in a sheet, as a typed one does. No formula reaches the network
  (audit `W412`, `W414`).
* **A paste from another Ambre application falls to text.** The bytes are the writing application's
  own shape, so a spreadsheet range pasted into a page arrives as tab-separated text.
* **Nothing rules on a drop.** Text or a file dropped onto the page is named as a gesture in three
  application documents and no command carries it.
* **A picture pasted in a sheet or on a board is ignored.** No application but Prose reads the
  HTML of a paste.

---

## 6. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| What a spreadsheet range carries, and how a pasted formula shifts | `2-Trame/features/ambre-spec-trame-clipboard.md` |
| What a drawing carries, and how a pasted identity is minted | `3-Toile/features/ambre-spec-toile-clipboard.md` |
| What formatted text carries, and what a rich paste inserts | `4-Prose/features/ambre-spec-prose-clipboard.md` |
| Which chords mean copy, cut and paste | `ambre-spec-commands.md` |
| Why the chords are not decoded again from the keyboard | `ambre-spec-text-input.md` |
| Why the UI thread may hold no document data at all | `ambre-spec-ui.md`, `UI-THREAD-020` |
| What a paste is allowed to write into the document | each application's editing feature |
