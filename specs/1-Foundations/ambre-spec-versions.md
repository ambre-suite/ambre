# AMBRE -- FEATURE: THE VERSIONS OF A DOCUMENT

**Type:** Horizontal (framework)
**Applications:** Prose, Trame, Toile

> A member finds what a document showed last week, reads it, and brings it back.
> A version of a document is a mark over its history, and never a copy of it.

This document owns the list of versions, how one opens and what a restore writes. Each application
owns what it leaves as it is. A Murmure channel keeps no version.

---

## 1. CONTRACT

The only mandatory read. Grammar and status values are normative in `ambre-spec-template.md`. The
prefix is `VERSION`, and it belongs to this document alone.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `VERSION-001` | `INV` | A version MUST hold a time, a kind, a frontier of the history, and at most a name and the name of its author. It MUST NOT hold content. | this spec section 3, the list | `ambre_crdt::versions::tests::a_version_holds_its_name_its_time_and_its_frontier` | none | verified |
| `VERSION-002` | `INV` | A document of Prose, Trame or Toile MUST keep its history from the first operation. It MUST refuse a snapshot that lost the start of it. | this spec section 3, the history | Prose `ambre_prose::logic::versions::tests::a_document_keeps_its_whole_history`; Trame `ambre_trame::logic::versions::tests::a_workbook_keeps_its_whole_history`; Toile `ambre_toile::logic::state::versions::tests::a_board_keeps_its_whole_history` -- the export is whole, and a cut one changes nothing; lint-wall -- the `clippy.toml` of each crate that links the engine refuses the two exports that cut a history | none | verified |
| `VERSION-003` | `CONC` | Each device MUST list the same automatic versions, at most one per hour, whatever number of members marked one. | this spec section 3, the automatic versions; `ambre-spec-budgets.md section 8` | `ambre_crdt::versions::tests::one_automatic_version_shows_per_hour_on_every_device` -- two members mark at once; `::an_automatic_version_is_due_after_an_hour_with_none`; `ambre_logic::versions::tests::an_hour_of_work_marks_one_version` -- the mark is over what stood before the first change | none | verified |
| `VERSION-013` | `INV` | An undo MUST NOT change the list of versions. | this spec section 3, the list; `ambre-spec-undo.md section 3` | `ambre_logic::versions::tests::an_undo_leaves_the_versions` | none | verified |
| `VERSION-014` | `INV` | The list MUST leave out an entry with no time, no known kind or no frontier. | this spec section 3, the list | `ambre_crdt::versions::tests::an_entry_a_peer_wrote_wrong_is_not_listed` | none | verified |
| `VERSION-016` | `OBS` | A version MUST show as its author the member whose session marked it, or nobody. | this spec section 3, the list; `ambre-spec-op-authorship.md` | `ambre_crdt::versions::tests::a_version_names_the_member_who_marked_it` -- another member writes a name over it, and it shows nobody | none | verified |

### 1.2 A member keeps the list

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `VERSION-019` | `POST` | The page MUST show each change of the list while the list is open, and hear of none once it is closed. | this spec section 4, the messages | `ambre_logic::versions::tests::the_page_hears_the_list_it_shows`; `::the_page_hears_of_the_version_a_colleague_marks`; `ambre_app::version_history_form_state::tests::the_list_shows_what_was_told`; `ambre_app::shell::version_desk::tests::the_ambre_menu_opens_the_version_history` -- wasm tier, from the menu, the palette and the chord of the panel | none | verified |
| `VERSION-022` | `POST` | A saved or renamed version MUST take the name the member typed, trimmed. | this spec section 5, the panel; `ambre-spec-budgets.md section 6` | `ambre_app::version_history_form_state::tests::a_name_is_sent_once_it_follows_the_rule`; `ambre_app::shell::version_desk::tests::a_member_names_a_version` -- wasm tier, from the button and from the menu of a version | none | verified |
| `VERSION-010` | `FRAME` | A deleted version MUST NOT take any content away, and one press MUST put it back. | this spec section 3, the list | `ambre_crdt::versions::tests::a_deleted_version_leaves_the_list_and_comes_back`; `ambre_app::version_history_form_state::tests::a_deleted_version_leaves_the_canvas`; `ambre_app::shell::version_desk::tests::a_member_deletes_a_version_and_takes_it_back` -- wasm tier, from the menu and the notice | none | verified |

### 1.3 A member opens a version

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `VERSION-005` | `POST` | An open version MUST show what the document showed at its frontier. | this spec section 3, the old state | `ambre_convert::loader::wasm_tests::an_earlier_version_reads_through_the_built_versions_module` -- run by `just test-wasm` in the browser; `ambre_logic::versions::tests::a_version_opens_beside_its_document`; `ambre_app::version_history_form_state::tests::the_canvas_goes_from_version_to_version`; `ambre_prose::ui::state::tests::a_document_shown_afresh_is_counted_with_no_change`; `ambre_app::shell::version_desk::tests::an_open_version_reads_only` -- wasm tier, from a press in the list, and back; `ambre_belt::versions::tests::a_saved_version_opens_and_comes_back` -- in the served build | none | verified |
| `VERSION-007` | `FRAME` | An open version MUST NOT take a write, reach the relay or the store, or outlive its document. | this spec section 4, the second state | `ambre_logic::versions::tests::an_open_version_takes_no_write` -- each command of a page; `::a_version_opens_beside_its_document`; `::a_version_goes_with_its_document`; `ambre_app::version_history_form_state::tests::another_document_starts_with_no_version`; `ambre_app::shell::version_desk::tests::an_open_version_reads_only` -- wasm tier, two keys on the canvas write nothing | none | verified |
| `VERSION-006` | `FAIL` | Given a version that does not open, the page MUST say why and keep the document on the canvas. | this spec section 5, a failure | `ambre_logic::versions::tests::a_module_that_does_not_come_leaves_the_document_open`; `::a_version_left_too_soon_opens_nothing`; `ambre_app::version_history_form_state::tests::a_version_that_does_not_open_says_why`; `ambre_app::shell::version_desk::tests::a_version_that_does_not_open_says_so` -- wasm tier | none | verified |
| `VERSION-020` | `POST` | An open version MUST show the pictures its document held then. | this spec section 4, the second state; `ambre-spec-media.md` | `ambre_logic::versions::tests::the_pictures_of_a_version_come_from_its_document` | none | verified |
| `VERSION-021` | `POST` | A copy of a version MUST hold what the version shows, and follow the rules of `ambre-spec-duplicate.md`. | this spec section 4, the copy; `DUP-002` | `ambre_logic::versions::tests::a_copy_of_a_version_holds_what_it_shows` -- the version closes first; `ambre_app::version_history_form_state::tests::a_copy_takes_the_version` | none | verified |
| `VERSION-004` | `FRAME` | A viewer who reads or copies a version MUST NOT change the list or the document. | this spec section 5, the roles | `ambre_logic::versions::tests::a_viewer_reads_the_versions_alone`; `ambre_app::shell::version_desk::tests::a_viewer_reads_and_copies` -- wasm tier, no control that writes | none | verified |

### 1.4 A member restores a version

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `VERSION-008` | `POST` | A restore MUST make the document show what the version shows, after a version that marks what it replaces. | this spec section 3, the restore | `ambre_crdt::rewind::tests::a_document_goes_back_to_what_it_showed`; `::any_run_of_edits_goes_back`; `ambre_logic::versions::tests::a_restore_marks_what_it_replaces`; Prose `ambre_prose::logic::versions::tests::every_key_of_a_document_comes_back`; `::a_document_shows_its_version_again`; Trame `ambre_trame::logic::versions::tests::every_key_of_a_workbook_comes_back`; `::a_swept_row_comes_back`; `::a_workbook_shows_its_version_again`; Toile `ambre_toile::logic::state::versions::tests::every_key_of_a_board_comes_back`; `::a_board_shows_its_version_again` -- each key an application stores; `ambre_app::version_history_form_state::tests::a_restore_asks_first`; `::a_refused_restore_is_said`; `ambre_app::shell::version_desk::tests::a_member_restores_a_version_and_takes_it_back` -- wasm tier, from the press; `ambre_belt::versions::tests::a_saved_version_opens_and_comes_back` -- in the served build | none | verified |
| `VERSION-009` | `FRAME` | A restore MUST NOT change the comments, the reactions, the sessions or the list of versions. | this spec section 3, the restore | `ambre_crdt::rewind::tests::what_the_rules_leave_stays_as_it_is_now`; Prose `ambre_prose::logic::versions::tests::the_review_after_a_restore`; `::every_key_of_a_document_comes_back`; Trame `ambre_trame::logic::versions::tests::every_key_of_a_workbook_comes_back`; Toile `ambre_toile::logic::state::versions::tests::every_key_of_a_board_comes_back` | none | verified |
| `VERSION-011` | `POST` | One undo MUST take a restore back whole, and leave each edit made since. | this spec section 3, the undo | `ambre_crdt::rewind::tests::one_undo_takes_a_restore_back`; `ambre_logic::versions::tests::a_restore_marks_what_it_replaces`; `::an_edit_after_a_restore_stays`; Prose `ambre_prose::logic::versions::tests::a_document_shows_its_version_again`; Trame `ambre_trame::logic::versions::tests::a_workbook_shows_its_version_again`; Toile `ambre_toile::logic::state::versions::tests::a_board_shows_its_version_again`; `ambre_app::version_history_form_state::tests::a_restore_asks_first`; `ambre_app::shell::version_desk::tests::a_member_restores_a_version_and_takes_it_back` -- wasm tier, from the notice | none | verified |
| `VERSION-012` | `POST` | In Prose, a block hidden since MUST show again under its own identity. A block made since MUST hide. | this spec section 3, the restore; `ambre-spec-undo.md section 3` | `ambre_crdt::rewind::tests::the_nodes_of_a_tree_come_back`; Prose `ambre_prose::logic::versions::tests::a_document_shows_its_version_again`; `::a_swept_paragraph_comes_back` | none | verified |
| `VERSION-018` | `POST` | In Prose, a suggestion a restore brings back MUST keep the name of its first author and bind to the member who restored. | this spec section 3, the restore; `DUP-004` | `ambre_prose::logic::versions::tests::the_review_after_a_restore` | none | verified |

### 1.5 Two members at once

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `VERSION-015` | `CONC` | The words a member types in a text both states hold MUST stay when another member restores a version. | this spec section 2 | `ambre_crdt::rewind::tests::the_words_of_a_colleague_stay_in_a_restored_text` | none | verified |
| `VERSION-017` | `CONC` | A block two members bring back at once MUST show once on every device. | this spec section 3, the restore; `PROSE-201` | `ambre_crdt::rewind::tests::a_node_brought_back_names_the_one_it_replaces`; `ambre_prose::logic::versions::tests::a_paragraph_two_members_bring_back_shows_once` | none | verified |

### 1.6 A member shares the document

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `VERSION-023` | `POST` | The Share dialog MUST tell a member who invites that a new member reads the older versions. It MUST offer them a copy without those. | this spec section 5, the sharing | `ambre_app::shell::people::tests::share_offers_a_copy_without_the_history` -- wasm tier, from the Share button | none | verified |

**Frame:** a copy never writes to its source (`DUP-010`).

* **Budget.** four rows of `ambre-spec-budgets.md`: the versions module in section 5 and the name of
  a version in section 6. Section 8 holds the hour of an automatic version and the answer deadline.
* **Boundary.** a version travels in a sealed delta, as any edit. The relay learns neither its name
  nor its existence.
* **Verification.** 23 `verified`, by host tests of the CRDT walk, of each application and of the
  Logic thread, and by the page in the wasm tier.

---

## 2. TWO MEMBERS AT ONCE

| Alice does | Bob does | Both read | Test |
|---|---|---|---|
| restores a version | types in a text both states hold | the version, with the words of Bob (`VERSION-015`) | `ambre_crdt::rewind::tests::the_words_of_a_colleague_stay_in_a_restored_text` |
| restores a version | types in a block the version does not hold | the version. The block hides, and the words of Bob with it | `ambre_crdt::rewind::tests::the_nodes_of_a_tree_come_back` |
| restores a version that holds a gone block | restores the same version | one block (`VERSION-017`) | `ambre_prose::logic::versions::tests::a_paragraph_two_members_bring_back_shows_once` |
| types after an hour of rest | types at the same time | one automatic version (`VERSION-003`) | `ambre_crdt::versions::tests::one_automatic_version_shows_per_hour_on_every_device` |

---

## 3. MODEL

**The list.** The root map `versions` of each document holds one map per version, under an identifier
its author draws.

| Key | Value |
|---|---|
| `at` | the time, by the clock of the author's device: a claim |
| `kind` | automatic, saved by a member, or marked before a restore |
| `frontier` | the point of the history the version names, in the encoding of the engine |
| `name` | absent, or the name a member gave; each kind may take one |
| `author` | the name the author showed then, which a reader binds to the session (`VERSION-016`) |
| `gone` | present once a member deleted the version: the entry stays, so it can come back |

A peer writes this map, so a reader checks each entry (`VERSION-014`). The writes of the list carry a
commit origin of their own, which an undo skips (`VERSION-013`).

**The history.** The engine reaches an old state through each operation since the birth of the
document. So nothing may cut the history of these three applications (`VERSION-002`).

**The automatic versions.** The first local change after an hour with no version marks the state
before that change. When two members mark at the same time, both entries stay. Each device lists the
first of the two, and a named one always shows (`VERSION-003`).

**The old state.** A walk to an old state expands the whole history in memory. On 2026-12-26 a
document of 240 000 edits took 269 MB, and a wasm memory never shrinks. So a converter module holds
the engine and that walk alone, in a memory of its own (`ambre-spec-architecture.md section 2`).

**The restore.** `ambre_crdt::rewind` compares the two states and writes the difference, as ordinary
edits of the member who restores.

| What the document holds | What the restore writes |
|---|---|
| the same as the version | nothing |
| another value, or another text | the difference alone |
| a block hidden since | the block shows again (`VERSION-012`) |
| a block gone for good since | a new block, which names the one it replaces (`PROSE-201`) |
| a block made since | the block hides, or goes where the application hides none |
| comments, reactions, sessions, versions, the schema version | nothing: they stay as they are (`VERSION-009`) |

**The undo.** The difference is one step of the undo stack. The notice of the restore undoes it, with
the version that marked the state before. After a later edit the notice changes nothing, and that
version is still in the list (`VERSION-011`).

**Code.** `ambre_crdt::versions` holds the list, `ambre_crdt::rewind` the restore, and
`ambre_logic::versions` the steps. `versions.rs` in each application holds what stays.

---

## 4. THREADS AND MESSAGES

| Question | Answer |
|---|---|
| The messages | the page sends `LogicCommand::Versions` and hears `UiEvent::Versions`. A page that shows no list hears of none (`VERSION-019`) |
| The second state | the Logic thread holds the open version as a second document, under an identity no other thread knows |
| Why it takes no write | its role is viewer and it has no session, so the gates that refuse a viewer refuse each write (`VERSION-007`) |
| Its pictures | they come from the document, whose key seals them (`VERSION-020`) |
| Its end | the member closes it, opens another version, or closes the document (`VERSION-007`) |
| The copy | the copy of `ambre-spec-duplicate.md`, run on the second state (`VERSION-021`) |
| The module | it downloads on the first version a device opens, and stays in the cache of the browser. Its memory goes after an answer that passes the bound of `ambre-spec-budgets.md section 6` |

---

## 5. SURFACE

**The panel.** The list takes the place of the context panel, and a sheet on a phone. It groups the
versions by day, the newest first. A box keeps the named ones alone.

**The header.** While a version is open, the header shows its name, its time and "Read only" in place
of the document name. On a phone, the copy and the restore are at the foot of the page.

**The roles.** An owner and an editor save, name, delete and restore. A viewer reads and copies
(`VERSION-004`).

**The sharing.** A new member receives the whole history. The Share dialog says it, above a button
that copies the document without it (`VERSION-023`).

| Trigger | Behaviour |
|---|---|
| Version history, in the Ambre menu or the palette | the panel lists the versions (`VERSION-019`, `CHROME-379`) |
| Save this version, in the panel | a form takes a name, then the list shows the version (`VERSION-022`) |
| a press on a version | the canvas shows it, read only (`VERSION-005`) |
| the menu of a version | Name this version, Make a copy, and Delete on a named one (`VERSION-022`, `VERSION-010`) |
| Back, in the header | the canvas shows the document (`VERSION-005`) |
| Restore, in the header | a dialog asks, then the document shows the version and a notice offers Undo (`VERSION-008`, `VERSION-011`) |
| the panel chord, or the close | the context panel comes back (`VERSION-019`) |

**A failure.** The panel says one of these, and the canvas keeps the document (`VERSION-006`).

| Cause | Words |
|---|---|
| the module never came, and the device is offline | Connect once to open old versions. |
| the module stopped, for want of memory | This device could not open this version: it lacks the memory. The document is not changed. |
| the document lacks the operations, or the state does not read | This version could not be opened. The document is not changed. |

---

## 6. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A mark over the history | a sealed snapshot beside the document | the snapshot of a document already carries its history, so each version would store the content again. On 2026-12-26 one took 2.1 MB against 62 bytes for a mark, and the relay would learn that it exists |
| The restore is an edit | a rewind of the document, or a fork of it | a rewind loses what a colleague writes meanwhile, and a fork leaves two documents to merge by hand |
| The restore writes the difference | the `revert_to` call of the CRDT engine | it brings a deleted node back under a new identity, deletes nodes for good, and takes back the comments, the sessions and the list of versions |
| The old state opens in a module with its own memory | the converter thread, on the heap of the page | the peak would stay on the page until a reload, for a rare action |
| A long document opens its versions | a ceiling on its size | the long documents need versions most |
| Owner and editors delete | the owner alone | the relay reads no delta, so the rule would bind honest clients only |

---

## 7. NOT BUILT, AND NOT YET RULED

* **An edit in a block a restore hides has no version of its own.** The words are in the history, and
  no mark names them. The proposal is that the client whose edit lands there marks its own state.
* **A comment on a block gone for good loses its place.** The block comes back under a new identity,
  and the comment reads as one whose text is deleted.
* **The words of the Share dialog are a proposal.** The owner rules on them.
* **No phone was measured.** The figures of section 3 come from Chromium on a desktop.

---

## 8. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| How an undo hides and shows a block | `ambre-spec-undo.md` |
| What a copy carries | `ambre-spec-duplicate.md` |
| How a converter module loads and answers | `ambre-spec-architecture.md section 2` |
| When a removed picture leaves the relay | `ambre-spec-media.md` |
| Which place of the page shows the panel | `ambre-spec-shell.md` |
