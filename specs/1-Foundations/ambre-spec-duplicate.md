# AMBRE -- FEATURE: DUPLICATE A DOCUMENT

**Type:** Horizontal (framework)
**Applications:** Prose, Trame, Toile

> A member who starts from an existing document asks for a copy of it. The copy is a document of
> its own: a new key, one member, and none of the history of the first one.

This document owns what a copy carries and the order of its steps. The menu that asks for one
belongs to the launcher and to the shell.

---

## 1. CONTRACT

The only mandatory read. Grammar and status values are normative in `ambre-spec-template.md`. The
prefix is `DUP`, and it belongs to this document alone.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `DUP-009` | `INV` | Each delta of a copy MUST hold one operation alone, or stay within the goal of `ambre-spec-budgets.md section 8`. | this spec section 3, the content; `ambre-spec-budgets.md section 8` | `ambre_logic::copy_task::tests::a_long_document_is_cut_into_deltas` -- 60 000 cells leave in several deltas under the goal, and a reader that applies them holds each cell | none | verified |
| `DUP-012` | `INV` | The read of the source and the write of the content MUST run on the converter thread, over one snapshot of the source. An edit of the source MUST be in the copy whole or not at all. | this spec section 3, the threads; `ARCH-098`; `ambre-spec-budgets.md section 1` | `ambre_logic::duplicate::tests::an_edit_during_a_copy_is_in_it_whole_or_not_at_all` -- the copy waits on that thread twice. It holds the edit made before the read, and none made after; `ambre_logic::converter_thread::respawn_tests::a_document_of_each_application_is_copied_on_a_real_converter_thread` -- run by `just test-wasm` in the browser | none | verified |

### 1.2 A member copies a document

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `DUP-001` | `POST` | A copy MUST take its name only once the relay holds the whole of its content. | this spec section 3, the steps; `ambre-spec-server.md`, `SRV-462` | `ambre_logic::duplicate::tests::a_copy_takes_its_name_last` -- no rename leaves before the release of the copy, and the view hears of the copy after the rename; `::a_source_no_view_shows_leaves_memory_once_read`; `::a_source_closed_too_soon_is_still_read` | none | verified |
| `DUP-002` | `POST` | A copy MUST read as its source does for the member who copies it, but for what `DUP-004`, `DUP-005` and `DUP-006` change. | this spec section 3, the content | `ambre_crdt::replant::tests::a_copy_reads_as_its_source` -- each kind of container; `::a_root_the_source_lost_is_emptied`; `::the_scaffolding_of_the_target_stays`; Prose `ambre_logic::a_copy_of_every_fixture_reads_as_its_source`; Trame `ambre_logic::a_copy_of_every_fixture_reads_as_its_source`; Toile `ambre_logic::a_copy_of_every_fixture_reads_as_its_source` -- the canonical dump of each fixture and of its copy are equal | none | verified |
| `DUP-011` | `POST` | A copy MUST hold no operation of its source. | this spec section 3, the content; `ambre-spec-zero-knowledge.md` | `ambre_crdt::replant::tests::a_copy_holds_no_history` -- a deleted word is in no byte of the copy, and one session wrote it; Prose `ambre_prose::logic::duplicate::tests::what_was_hidden_is_not_copied`; Trame `ambre_trame::logic::duplicate::tests::what_was_deleted_is_not_copied`; Toile `ambre_toile::logic::state::duplicate::tests::the_comments_of_a_board_stay_behind` -- the export of every operation of the copy lacks the word | none | verified |
| `DUP-003` | `POST` | Each place of a copy that names a node of its source MUST name the node that stands for it. | this spec section 3, the content | `ambre_crdt::replant::tests::what_names_a_node_follows_it` -- a register, a key and the name of a root; `::a_key_takes_the_name_its_rule_gives`; `ambre_prose::logic::duplicate::tests::a_reference_follows_its_target` -- the target packed in a cross reference | none | verified |
| `DUP-004` | `POST` | In Prose and Trame, each reply and each suggestion MUST keep the name of its first author and bind to the member who copied it. | this spec section 3, the review; `ambre-spec-op-authorship.md`; `DOCFILE-024` | Prose `ambre_prose::logic::duplicate::tests::the_review_keeps_its_names_and_binds_to_the_copier`; Trame `ambre_trame::logic::duplicate::tests::a_thread_keeps_its_names_and_binds_to_the_copier` -- the name reads as the first author, and the user as the copier | none | verified |
| `DUP-005` | `FAIL` | In Prose and Trame, given a reply or a suggestion that binds to no user, the copy MUST leave it out. | this spec section 3, the review; `DUP-004` | Prose `ambre_prose::logic::duplicate::tests::an_unbound_review_stays_out_of_the_copy`; Trame `ambre_trame::logic::duplicate::tests::an_unbound_reply_stays_out_of_the_copy` -- the session of its author is unknown, and its text is in no byte of the copy | none | verified |
| `DUP-006` | `POST` | In Toile, a copy MUST hold no comment and no reaction. | this spec section 3, the review | Toile `ambre_toile::logic::state::duplicate::tests::the_comments_of_a_board_stay_behind` -- a board with a thread, and a copy with none | none | verified |
| `DUP-008` | `POST` | Each picture of a copy MUST be sealed under the key of the copy, at an address of its own. | this spec section 3, the pictures; `ambre-spec-media.md` | `ambre_logic::duplicate::tests::a_copy_takes_its_name_last` -- the bytes read from the source go up under the copy, and the content names the new address; `::a_lost_picture_does_not_stop_the_copy`; Prose `ambre_prose::logic::duplicate::tests::a_picture_takes_its_new_address`; Toile `ambre_toile::logic::state::duplicate::tests::a_picture_and_its_entry_take_the_new_address`; Trame `ambre_trame::logic::duplicate::tests::a_copy_names_its_own_picture_files`; `ambre_crdt::replant::tests::the_texts_under_a_key_are_read_at_any_depth` | none | verified |
| `DUP-007` | `FAIL` | Given a step that fails, the client MUST ask the relay to erase the draft, keep nothing of it on the device and report one failure. | this spec section 3, a failure; `ambre-spec-server.md`, `SRV-463` | `ambre_logic::duplicate::tests::a_failed_copy_leaves_nothing` -- the picture, the storage cap, the name and the open each fail in turn; `::a_copy_fails_with_its_converter_thread`; `::a_late_answer_revives_no_failed_copy`; `::a_refused_draft_deletes_nothing`; `::a_source_put_in_the_trash_fails_its_copy` | none | verified |
| `DUP-010` | `FRAME` | A copy MUST NOT write to its source. | this spec section 3, the steps; `DUP-001` | `ambre_prose::logic::duplicate::tests::what_was_hidden_is_not_copied` -- the version of the source is the same before and after, though the copy swept what it hides | none | verified |

* **Budget.** three rows of `ambre-spec-budgets.md section 8`: one delta of a copy, the answer
  deadline of a run, and the life of a draft.
* **Boundary.** the relay learns that an account made a document. It may guess the source from the
  number and the sizes of the pictures read just before the uploads.
* **Verification.** 12 `verified`, by host tests of the CRDT walk, of each application and of the
  Logic thread.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The copy holds | What Bob sees | Test |
|---|---|---|---|---|
| copies a report she shares with Bob | edits the report | what the report showed Alice, under a new key | his report alone, and no trace of the copy (`DUP-010`) | `ambre_logic::duplicate::tests::a_copy_takes_its_name_last` |
| reads a report as a viewer, and copies it | owns the report | the content, with Alice as its owner | nothing | `ambre_logic::duplicate::tests::a_copy_takes_its_name_last` |
| copies a report Bob commented | nothing | the comment, under the name of Bob, written by Alice (`DUP-004`) | nothing | `ambre_prose::logic::duplicate::tests::the_review_keeps_its_names_and_binds_to_the_copier` |
| copies a report | deletes it meanwhile | nothing: the copy fails (`DUP-007`) | the report in his trash | `ambre_logic::duplicate::tests::a_source_put_in_the_trash_fails_its_copy` |

---

## 3. MODEL

**CRDT containers.** none of its own. A copy holds the containers of its application.

**The steps.** The Logic thread leads them, whatever page the user is on:

1. Open the source, and wait until the relay has sent all of it.
2. Create a document with no name, which the relay holds as a draft (`SRV-462`).
3. Take one snapshot of the source, and list its pictures (`DUP-012`).
4. Open the copy, which gives it a session.
5. Seal each picture again, one at a time.
6. Write the content, send its deltas, and close the copy.
7. Once the relay holds each delta, send the name (`DUP-001`).

**The threads.** The read and the write of a long document run on the converter thread, as `CopyTask`
(`DUP-012`). Bytes cross and no state does. Both runs read one snapshot of the source, and leave out
what ended sessions hid. When that thread is gone, the copy fails (`DUP-007`).

**The content.** A snapshot carries each operation of its document. So a copy imports none, and
writes what the source shows anew, as one session of the copier (`DUP-011`). The copier is the
author of the whole text.

A node of a tree takes a new identifier, and each place that spells the old one follows
(`DUP-003`). The version of the schema and the registry of the sessions stay behind. A range of
operations past the goal is halved until it fits (`DUP-009`).

**The review.** A reader binds a reply to the user whose session wrote it, here the copier. An
imported file does the same (`DOCFILE-024`). An entry that binds to no user shows to nobody in the
source, and the copier must not sign it (`DUP-005`). A comment and a reaction of Toile name their
author by an account alone, so both stay behind (`DUP-006`).

**The pictures.** The address of an object comes from the key and the identifier of its document.
So an address of the source opens nothing in the copy. A picture the relay lost keeps its old
address, and the copy shows the gap the source shows.

**A failure.** The client asks the relay to erase the draft (`DUP-007`). When that fails too, the
relay erases the draft on its own (`SRV-463`).

**Code.** `ambre_crdt::replant` holds the walk, and `duplicate.rs` in each application what changes
on the way. `ambre_logic::duplicate` holds the steps, and `ambre_logic::copy_task` the two runs.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| `LogicCommand::Duplicate`, with a name in the language of the reader | the copy starts, and the page stays as it is |
| `UiEvent::Duplicated` with a document | the copy is whole and in the list |
| `UiEvent::Duplicated` with a failure | nothing is left of the copy |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Write the content anew | the export and the import of a `.ambre` file, without the file | the file carries the whole history, deleted text and authors included, and its pictures keep addresses that open under the key of the source alone |
| Write the content anew | a shallow snapshot of the source | it still names each session of the source, and it is no delta a session of the copier signed, so other clients refuse it |
| The name goes last | a flag that a second request clears | the rename is that second request already, so no new route and no half state between the two |
| The relay erases a draft after a delay | the client cleans at its next start | a user may never come back on that device, and the bytes count against their cap |
| The copier signs the review | leave each comment of Prose and Trame behind | a review often is the reason to copy a document, and an imported file keeps it too |
| The code of the walk stays in Main | a converter module of its own | the module needs the CRDT engine, 403 KB of brotli, to take less than 25 KB out of Main. It also needs a source of random numbers, and a module may import none (`ARCH-079`) |
| The client copies the document | the relay copies the document | the relay holds no key, so it cannot seal a picture again or drop the history |

---

## 6. NOT BUILT, AND NOT YET RULED

* **An edit made after step 3 is not in the copy.** The copy holds the source as it read it.
* **The snapshot is one piece.** The Logic thread exports it past its slice of 4 ms
  (`ambre-spec-budgets.md section 8`).
* **A row, a column and an element keep their identifiers.** Each holds the PeerID of the session that
  made it, a pseudonym. A member of the copy who is no member of the source reads it, and no name.
* **A copy waits while the relay is away.** A lost link in step 6 delays the copy until it is back. No
  step has a deadline of its own.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| How long a draft lives, and who erases it | `ambre-spec-server.md` |
| How a picture is sealed and addressed | `ambre-spec-media.md` |
| Who may read a document | `ambre-spec-membership.md` |
| What the menus and the toasts say | `ambre-spec-launcher.md`, `ambre-spec-shell.md` |
