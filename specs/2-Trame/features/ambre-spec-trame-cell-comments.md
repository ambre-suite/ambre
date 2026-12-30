# AMBRE -- FEATURE: CELL COMMENTS

**Type:** Vertical (feature)

> A user pins a note on a cell, and a teammate answers it later. The note stays on its cell when the
> rows are sorted or moved, and it stays readable once the point is settled.

A comment is the asynchronous half of working on a sheet together. It belongs to the cell, not to the
place the cell holds on the screen.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-051` | `INV` | A comment MUST stay on its cell through a sort, a move of its row or column, and an insert before it. | this spec section 3; `ambre-spec-trame-schema.md section 6` | `ambre_trame::logic::comments::tests::a_comment_follows_its_cell_through_a_sort_and_a_move` -- the thread reads on the cell of its value after a sort, a move and an insert above it | none | verified |
| `TRAME-FEAT-052` | `INV` | A comment whose row or column is deleted MUST stay in the workbook, listed as a comment without a cell. | this spec section 3; `4-Prose/features/ambre-spec-prose-comments.md section 3` | `ambre_trame::logic::comments::tests::a_comment_whose_row_is_deleted_stays_without_a_cell` -- the thread stays with no cell, and the delete command removes it | none | verified |
| `TRAME-FEAT-053` | `INV` | A reply MUST carry the person the session belongs to, never a name the command carries. | this spec section 3; `4-Prose/features/ambre-spec-prose-comments.md section 3` | `ambre_trame::logic::comments::tests::a_comment_opens_a_thread_on_the_active_cell` -- the reply carries the user and the name of the session | none | verified |
| `TRAME-FEAT-054` | `INV` | A reply MUST read only when every write to it resolves to the user it names. | this spec section 3; `AUTHOR-039` | `ambre_trame::logic::comments::tests::a_reply_another_user_rewrote_is_not_shown` -- a reply whose name a second user rewrote reads on neither peer, and that user's own reply reads | none | verified |
| `TRAME-FEAT-055` | `CONC` | Two users commenting on one cell at the same moment MUST each end with a thread of their own. | this spec section 2; section 5 | `ambre_trame::logic::comments::tests::two_peers_commenting_on_one_cell_keep_two_threads` -- two peers converge on the same two threads on the cell | none | verified |
| `TRAME-FEAT-056` | `CONC` | Two users replying to one thread at the same moment MUST both keep their reply, in one order on every screen. | this spec section 2 | `ambre_trame::logic::comments::tests::two_replies_at_once_converge_in_one_order` -- both replies stay, in one order on both peers | none | verified |
| `TRAME-FEAT-057` | `INV` | The undo history MUST hold no write of a comment command. | this spec section 3; `3-Toile/features/ambre-spec-toile-comments.md section 5` | `ambre_trame::logic::comments::tests::undo_takes_back_the_edit_and_never_the_comment` -- one undo reverts the cell and keeps the thread, and the redo restores the cell | none | verified |

### 1.2 Comment on a cell

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-058` | `POST` | Commenting MUST leave one open thread on the active cell, carrying the first reply. | this spec section 3 | `ambre_trame::logic::comments::tests::a_comment_opens_a_thread_on_the_active_cell` -- one open thread on the active cell, its first reply the text; `ambre_app::shell::trame_entries::a_thread_lives_from_its_entry_to_its_deletion` | none | verified |
| `TRAME-FEAT-059` | `FAIL` | Given an empty text, or a session with no user, commenting MUST change nothing. | this spec section 3 | `ambre_trame::logic::comments::tests::an_empty_comment_or_no_user_writes_nothing` -- an empty text and a session with no user write no delta | none | verified |
| `TRAME-FEAT-060` | `FRAME` | Commenting MUST NOT change the value or the style of the cell. | this spec section 3 | `ambre_trame::logic::comments::tests::a_comment_leaves_the_cell_value_as_it_was` -- the cell reads the same text before and after | none | verified |

### 1.3 Reply to a thread

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-061` | `POST` | A reply MUST land at the end of its thread. | this spec section 3; `PROSE-FEAT-079` | `ambre_trame::logic::comments::tests::a_reply_appends_and_reopens_a_resolved_thread` -- the reply lands after the first; `ambre_app::shell::trame_entries::a_thread_lives_from_its_entry_to_its_deletion` | none | verified |
| `TRAME-FEAT-066` | `POST` | Replying to a resolved thread MUST mark it open again. | this spec section 3; `PROSE-FEAT-079` | `ambre_trame::logic::comments::tests::a_reply_appends_and_reopens_a_resolved_thread` -- the resolved thread reads open after the reply; `ambre_app::shell::trame_entries::a_thread_lives_from_its_entry_to_its_deletion` | none | verified |
| `TRAME-FEAT-067` | `FRAME` | A reply MUST NOT change the replies its thread already holds. | this spec section 3 | `ambre_trame::logic::comments::tests::a_reply_appends_and_reopens_a_resolved_thread` -- the first reply reads as written; `ambre_trame::logic::comments::tests::two_replies_at_once_converge_in_one_order` -- the root reply stays first on both peers | none | verified |
| `TRAME-FEAT-062` | `FAIL` | Given a thread the sheet no longer holds, a reply MUST change nothing. | this spec section 3 | `ambre_trame::logic::comments::tests::a_command_on_a_missing_thread_writes_nothing` -- a reply, a resolve and a delete on an unknown thread write no delta | none | verified |

### 1.4 Correct a reply

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-108` | `POST` | A correction MUST put the new text in place of the old one for every member, and keep no earlier text in view. | this spec section 3; `PROSE-UI-684` | `ambre_trame::logic::comments::tests::the_author_corrects_a_reply_and_it_says_so` -- both members read the new text, and an undo leaves it | none | verified |
| `TRAME-FEAT-109` | `POST` | A corrected reply MUST carry when its author corrected it, beside when they wrote it. | this spec section 3; `PROSE-UI-684` | `ambre_trame::logic::comments::tests::the_author_corrects_a_reply_and_it_says_so` -- both stamps read, and the other reply has one | none | verified |
| `TRAME-FEAT-110` | `FAIL` | Given another author, a blank text, the text it already holds or a reply that is gone, a correction MUST change nothing. | this spec section 3; `AUTHOR-039` | `ambre_trame::logic::comments::tests::a_correction_that_changes_nothing_writes_nothing` -- each of the four writes no delta | none | verified |
| `TRAME-FEAT-111` | `FRAME` | A correction MUST NOT change another reply, the state of the thread, or the cell. | this spec section 3 | `ambre_trame::logic::comments::tests::the_author_corrects_a_reply_and_it_says_so` -- the thread stays resolved, the second reply and the cell as they were | none | verified |

### 1.5 Resolve, reopen or delete a thread

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-063` | `POST` | Resolving a thread MUST mark it resolved and keep every reply, and reopening it MUST mark it open. | this spec section 3 | `ambre_trame::logic::comments::tests::a_reply_appends_and_reopens_a_resolved_thread` -- a resolve marks the thread resolved and keeps its reply, and a second resolve writes nothing; `ambre_app::shell::trame_entries::a_thread_lives_from_its_entry_to_its_deletion` | none | verified |
| `TRAME-FEAT-064` | `POST` | Deleting a thread MUST remove it with its replies, and leave its cell as it was. | this spec section 3 | `ambre_trame::logic::comments::tests::a_comment_whose_row_is_deleted_stays_without_a_cell` -- the delete removes the thread whole; `ambre_app::shell::trame_entries::a_thread_lives_from_its_entry_to_its_deletion` | none | verified |
| `TRAME-FEAT-065` | `FRAME` | Resolving, reopening or deleting a thread MUST NOT change the value or the style of its cell. | this spec section 3 | `ambre_trame::logic::comments::tests::settling_a_thread_leaves_its_cell_alone` -- the cell reads the same text and weight after each of the three | none | verified |

### 1.6 Open a workbook from a file

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-FEAT-068` | `POST` | Opening a Trame file MUST show each reply it holds under the name the file gives, written by the user who opens it. | this spec section 3; `DOCFILE-024`; `AUTHOR-039` | `ambre_trame::logic::comments::tests::the_replies_of_an_opened_file_show_under_their_names_as_the_openers` -- the reply hidden after the load shows under the file's name and the opener's user | none | verified |
| `TRAME-FEAT-069` | `FRAME` | Opening a Trame file MUST NOT send the claim of its replies to the relay, nor leave it to an undo. | this spec section 3; `DOCFILE-024` | `ambre_trame::logic::comments::tests::the_replies_of_an_opened_file_show_under_their_names_as_the_openers` -- no delta flushes, an undo keeps the reply, and a second claim writes nothing | none | verified |

### 1.7 See the comments

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TRAME-UI-221` | `OBS` | A cell that holds an open thread MUST show a mark in its top-right corner, and a cell with none MUST show no mark. | this spec section 4 | `ambre_trame::ui::renderer::tests::an_open_thread_marks_the_corner_of_its_cell` -- the open thread draws one span per pixel of the mark, and a resolved thread draws none | none | verified |
| `TRAME-UI-222` | `OBS` | The context panel MUST show the threads of the active cell, and offer a field that comments on it. | this spec section 4 | `ambre_trame::ui::comments::tests::the_section_shows_the_threads_of_the_active_cell_alone` -- the threads of another cell or of none stay out; `ambre_trame::ui::panel::tests::a_lone_cell_and_a_range_show_one_order_of_sections` -- the section closes the list, open; `ambre_trame::tests::chrome_ui::the_comments_section_shows_the_threads_of_the_active_cell` -- wasm tier, the reply under its name, then a move of the active cell | none | verified |
| `TRAME-UI-224` | `OBS` | The comments section MUST NOT send a comment or a reply whose text is blank. | this spec section 4 | `ambre_trame::ui::comments::tests::each_control_becomes_its_comment_command` -- a blank comment and an empty reply become no command, and each other press its command | none | verified |
| `TRAME-UI-225` | `OBS` | The context menu of a cell MUST end on Comment, which shows the panel, opens its comments section and puts the caret in its comment field. | this spec section 4; `CHROME-215` | `ambre_trame::ui::commands::tests::the_cell_menu_lists_the_rows_of_the_mockup` -- the last group of the cell menu; `ambre_trame::ui::panel::tests::the_sheet_menu_opens_on_the_clipboard_then_reaches_the_panel` -- the comments section reaches the entry; `ambre_app::shell::trame_entries::a_thread_lives_from_its_entry_to_its_deletion` | none | verified |
| `TRAME-UI-354` | `OBS` | The button that posts a comment, and the one that sends a reply, MUST be off while their field holds no words. | this spec section 4 | `ambre_app::shell::trame_off::an_empty_comment_is_not_posted` -- wasm tier, the comment | none | verified |
| `TRAME-UI-223` | `OBS` | The marks and the panel MUST show the comments as they stand after a change of a peer, a sort or a move. | this spec section 4 | `ambre_trame::logic::comments::tests::a_peer_change_sends_the_threads_again` -- a peer's thread and a peer's insert send the threads, placed again; `ambre_trame::logic::comments::tests::a_window_answer_sends_the_threads_only_after_a_change` -- a window answer sends them once per change | none | verified |
| `TRAME-UI-341` | `OBS` | The comments section MUST offer to correct each reply of the user, and no other reply. | this spec section 4; `TRAME-FEAT-108` | `ambre_app::shell::trame_entries::the_author_corrects_their_reply` -- from Comment to the new text; `ambre_trame::tests::chrome_ui::a_reply_of_a_peer_leaves_what_the_user_types` -- one Edit button for two replies; `ambre_trame::ui::comment_edit_form_state::tests::a_save_sends_the_new_text_of_that_reply` | none | verified |
| `TRAME-UI-342` | `OBS` | The comments section MUST NOT send a correction that is blank, unchanged or given up. | this spec section 4; `TRAME-FEAT-110` | `ambre_trame::ui::comment_edit_form_state::tests::a_blank_unchanged_or_dismissed_correction_sends_nothing`; `ambre_app::shell::trame_entries::the_author_corrects_their_reply` -- Save is off on a blank text, and Escape keeps the reply | none | verified |
| `TRAME-UI-343` | `OBS` | A corrected reply MUST read "edited" beside its day. | this spec section 4; `TRAME-FEAT-109` | `ambre_app::shell::trame_entries::the_author_corrects_their_reply` | none | verified |
| `TRAME-UI-344` | `INV` | A reply of another user MUST leave what the user types in the same thread, and the focus of the field, as they are. | this spec section 4; `CHROME-695` | `ambre_trame::tests::chrome_ui::a_reply_of_a_peer_leaves_what_the_user_types` -- a reply lands over a half-typed reply and an open correction | none | verified |

* **Budget.** none of its own yet. The sheet sends its threads to the view only when the workbook
  changed since the last send, so a scroll sends none.
* **Boundary.** none of its own: a comment is document content, and `ZK-001` seals every payload
  before it leaves the client.
* **Verification.** 33 `verified`.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| comments on B2 | comments on B2 at the same moment | two threads on the cell | both threads in the panel of B2 (`TRAME-FEAT-055`) | `logic::comments::tests::two_peers_commenting_on_one_cell_keep_two_threads` |
| replies to a thread | replies to it at the same moment | both replies, in list order | the same two replies in the same order (`TRAME-FEAT-056`) | `logic::comments::tests::two_replies_at_once_converge_in_one_order` |
| sorts the rows | reads the comment of B2 | the row order changed, the thread unchanged | the mark on the cell whose value moved (`TRAME-FEAT-051`) | `logic::comments::tests::a_comment_follows_its_cell_through_a_sort_and_a_move` |
| deletes row 2 | reads the panel | the thread, its cell gone | no mark, and the thread listed without a cell (`TRAME-FEAT-052`) | `logic::comments::tests::a_comment_whose_row_is_deleted_stays_without_a_cell` |
| comments, then presses `Ctrl+Z` | reads the comment | the comment | the comment on both screens, and Alice's last edit reverted (`TRAME-FEAT-057`) | `logic::comments::tests::undo_takes_back_the_edit_and_never_the_comment` |

---

## 3. MODEL

**Containers.** `comments_{sheet}`, one entry per thread under a minted thread id
(`ambre-spec-trame-schema.md section 3`). An entry holds the anchor, the resolved flag and the reply
list. A reply holds the fields of a Prose reply: the display name, the user, the text and two
stamps. One says when it was written, the other when it was last corrected
(`4-Prose/features/ambre-spec-prose-comments.md section 3`).

**The anchor is the key of the cell**, the pair of line elements `cells_{sheet}` keys a value with.
A sort and a move change the order of the lines, never their elements, so the comment follows its
cell (`TRAME-FEAT-051`). A cut and its paste put the cell under another key, so the move writes the
anchor again (`features/ambre-spec-trame-clipboard.md`, `TRAME-389`). A deleted row leaves a key no
line places. The thread stays, listed without a cell (`TRAME-FEAT-052`).

**The author.** The engine stamps each reply with the user and the display name of the session,
never with the command's payload (`TRAME-FEAT-053`). A reader shows a reply only when every write to
it resolves to that user (`TRAME-FEAT-054`, `AUTHOR-039`).

**A reply is named by its operation.** `ReplyId` is the peer and the counter of the write that made
the reply, so a correction needs no stored id. The correction goes in the text the reply already
holds (`TRAME-FEAT-108`).

**Out of the undo history.** Every comment command commits under the comment origin, which the
history skips, as in Prose and Toile (`TRAME-FEAT-057`). The notes an Excel import brings belong to
its one undo step (`TRAME-IO-111`).

**A file that lands.** A `.ambre` file lands under a new document, so no reply resolves to its
writer. The opener writes each again under the file's name, outside the history and owing no delta
(`TRAME-FEAT-068`, `DOCFILE-024`).

**Commands** (`ambre_trame::message`): `AddComment { text, now }` on the active cell,
`ReplyComment { thread, text, now }`, `EditReply { thread, reply, text, now }`,
`SetCommentState { thread, state }` and `DeleteComment { thread }`. **Event:**
`SheetComments(threads)`, every thread of the active sheet, each with its cell or none, its state and
its readable replies.

**Steps, when a thread is created:**

1. refuse an empty text, or a session with no user (`TRAME-FEAT-059`);
2. materialize the lines of the active cell, and read its key;
3. mint a thread id, so two peers on one cell never collide (`TRAME-FEAT-055`);
4. write the anchor, the open flag, the reply list and the first reply in one pass, then commit under
   the comment origin.

**When the view hears of comments.** After each comment command, and after a remote batch that
reached a thread or a commented line. A window answer carries them once the workbook changed
(`TRAME-UI-223`).

**Code:** `ambre_trame::logic::comments` holds the commands and the read. The mark is painted by
`ambre_trame::ui::renderer::overlay`, and the panel section is `ambre_trame::chrome::comments`.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the comment field of the context panel, then Enter | a thread on the active cell (`TRAME-FEAT-058`) |
| the reply field of a thread | a reply, and a reopen when the thread was resolved (`TRAME-FEAT-061`, `TRAME-FEAT-066`) |
| Edit, beside a reply of the user | turns its text into a field. Enter or Save sends the correction, Escape or Cancel gives it up (`TRAME-UI-341`, `TRAME-UI-342`) |
| the resolve control of a thread | resolves it, or reopens it (`TRAME-FEAT-063`) |
| the delete control of a thread | removes it (`TRAME-FEAT-064`) |
| Comment, in the creation bar, the context menu of a cell or the palette | shows the panel and its comments section, the comment field focused (`TRAME-UI-225`) |

**The mark** is a small triangle in the top-right corner of a cell that holds an open thread
(`TRAME-UI-221`). A resolved thread shows no mark.

**The panel section** lists the threads of the active cell, and a field that comments on it
(`TRAME-UI-222`). Each reply stands under its author and its day. It holds the texts being typed and nothing
else: the rest is what the last `SheetComments` said. It shows over a cell that holds a thread, after
the data sections and before Sheet (`CHROME-436`). Comment and the "+" row open it over any other
cell, so Comment finds its field in the page. A blank text sends nothing (`TRAME-UI-224`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The anchor is the key of the cell | a position, `R{row}C{col}` | an insert above the note re-points it, the failure the line identity exists to answer (`ambre-spec-trame-schema.md section 6`) |
| A thread is its own entry under a minted id | one note per cell, keyed by the cell | two peers commenting on one cell collide on one key, and a merge drops a remark nobody chose to drop |
| A thread of a deleted line stays | deleting the thread with its line | the discussion is the record of why the line went, and an undo brings the line back |
| The Prose reply shape | a Trame shape of its own | one comment model across the suite, and one rule for its author (`AUTHOR-039`) |
| A comment is outside the history | commenting like any other write | `Ctrl+Z` reverts what the user typed in a cell; withdrawing a message a teammate read is a deletion |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A reply cannot be deleted alone.** The thread is deleted whole, by anyone.
* **The creation bar offers no comment yet.** It lands with its own story, which needs this one.
* **Nothing says who may comment.** A viewer's rights over a thread are a permission question no row
  covers (`ambre-spec-membership.md`).
* **A copy, a paste and a fill carry no comment.** A note stays on the cell it was written on.
