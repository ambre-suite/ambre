# AMBRE -- SPEC: PROSE CRDT SCHEMA
**Type:** Schema (persistence format, one document per application)

> The persisted shape of a Prose document: every Loro container, its key, its value, and the
> granularity at which two peers race. It owns identity, keys, merge granularity and the convergence
> properties that follow from that shape. It owns no gesture, no permission and no event.

---

## 0. SCOPE, AND THE MENTION RULE

A schema decision is often justified by an action. A block survives a move, an indent and a split,
and Loro's own `TreeID` answers concurrent minting. So an action appears here as a **cause**, never
as a **rule**.

| Position | Actions | Why |
|---|---|---|
| Container table (section 3), hierarchy (section 4) | forbidden | pure format |
| Container note (section 5), `Rationale` of a decision (section 6) | allowed, as a cause | the reason is the action |
| An invariant statement (section 1) | forbidden when it binds an action | "a footnote MUST NOT be inserted in a header" belongs to the footnotes feature |

**Budgets**, each with the destination its overflow takes:

| Cap | Overflow goes to |
|---|---|
| 600 words of prose for the whole document, outside tables and lists | a table, or nothing |
| 40 words for a container note (section 5) | section 6, whose `Rationale` column is not capped |

---

## 1. INVARIANTS

Prefix `PROSE`, shared with the feature documents: one prefix, one numbering, no renumbering.
`PROSE-002`, `-007`, `-008` and `-027` sit here because each states a property of the format, not
of the engine. `PROSE-089`, `-090`, `-091` and `-094` are the halves those four hid. Three of
them state what two peers reach rather than what one peer holds. `PROSE-085` to `-088`, `-093`,
`-095` and `-096` state format rules sections 2 to 5 already lean on and no row carried. Grammar and
status values are normative in `ambre-spec-template.md`.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-085` | `INV` | A block's identity MUST be the `TreeID` the tree mints; a position among siblings MUST NOT be used as a key. | this spec section 2 | structural -- `ambre_prose::logic::document::BodyKey::of` addresses a block by the `TreeID` alone, and no key of the node map holds a sibling position; `ambre_prose::logic::convergence_tests::a_block_a_peer_moved_keeps_every_reference_to_it` | none | verified |
| `PROSE-086` | `INV` | A reference to a block MUST still resolve after a move, an indent and a move into a table cell. | this spec section 2 | `ambre_prose::logic::blocks::tests::a_reference_survives_an_indent_and_a_move_into_a_table_cell`; `::a_reference_to_a_block_survives_a_move`; `ambre_prose::logic::convergence_tests::a_block_a_peer_moved_keeps_every_reference_to_it` | none | verified |
| `PROSE-087` | `INV` | An annotation's identity MUST be a `Uuid` minted by the peer that creates it, carried as the value of the mark that anchors it. | this spec section 2 | `ambre_prose::logic::notes::tests::a_note_lands_as_one_call_and_an_entry_holding_its_text`; `::a_note_keeps_its_identity_through_a_move_an_edit_and_a_remote_change` | none | verified |
| `PROSE-088` | `INV` | A body key MUST re-read as the pair it joins -- the tag and the tree id -- split on a separator neither half can carry. | this spec section 2 | `ambre_prose::logic::document::tests::a_body_key_re_reads_as_the_pair_it_joins`; `::neither_half_of_a_body_key_carries_the_separator`; `::a_name_that_is_not_a_body_key_reads_as_none` | none | verified |
| `PROSE-118` | `INV` | A user's deletion of a block MUST keep the node and its `TreeID`. | this spec section 2 | `ambre_prose::logic::blocks::tests::a_deleted_block_keeps_its_node_and_names_the_session_that_hid_it` | none | verified |
| `PROSE-122` | `INV` | A hidden block MUST carry the peer id of the session that deleted it. | this spec section 2 | `ambre_prose::logic::blocks::tests::a_deleted_block_keeps_its_node_and_names_the_session_that_hid_it` | none | verified |
| `PROSE-119` | `INV` | A hidden block, and every block under it, MUST read as gone to every reader of the document. | this spec section 2 | `ambre_prose::logic::blocks::tests::a_hidden_table_hides_every_block_under_it` | none | verified |
| `PROSE-120` | `INV` | An undo of a deletion MUST bring the block back under its own `TreeID`, with its body. | this spec section 2 | `ambre_prose::logic::blocks::tests::an_undone_deletion_brings_the_block_back_whole` | none | verified |
| `PROSE-121` | `INV` | A hidden block MUST NOT be removed for good while the session named in its marker still runs. | this spec section 2 | `ambre_prose::logic::sweep::tests::a_block_hidden_by_a_running_session_stays` -- the session's own pass, and a peer holding its caret, keep the block, and its undo still restores it; `::a_block_hidden_by_a_session_that_ended_is_removed_for_good` -- the converse, carried to the other peer; `::a_silent_session_runs_once_it_has_announced_itself` -- an announce, or a caret this peer cannot place, keeps the block; `::a_newcomer_is_answered_once`; `::a_session_whose_user_left_has_ended`; `::the_removal_is_no_step_of_the_undo_stack` | none | verified |
| `PROSE-002` | `INV` | All editable text MUST live in `LoroText`; a `LoroMap` MUST NOT hold body text. | this spec section 3 | structural -- `ambre_prose::logic::document::get_block_text` opens one root `LoroText` per leaf block, and `ambre_prose::logic::document::create_block` writes no text into the node map; `ambre_prose::logic::convergence_tests::two_peers_typing_in_one_paragraph_keep_both_sentences` | none | verified |
| `PROSE-089` | `CONC` | Two peers typing in the same paragraph MUST both keep their text: one author's sentence MUST NOT be lost to the other's write. | this spec section 3; this spec section 6 | `ambre_prose::logic::convergence_tests::two_peers_typing_in_one_paragraph_keep_both_sentences`; `::an_offline_edit_and_a_concurrent_one_both_land` | none | verified |
| `PROSE-007` | `INV` | A mark's expansion behaviour MUST come from `expand_type_for` alone: no call site MUST decide it. | this spec section 3 | structural -- `ambre_prose::logic::document::mark::configure` builds the document's whole style configuration from `expand_type_for`, and no write path names an expansion; `ambre_prose::logic::document::mark::tests::a_formatting_mark_swallows_an_insertion_at_its_edge`; `::an_anchor_mark_never_swallows_an_insertion` | none | verified |
| `PROSE-090` | `INV` | `expand_type_for` MUST be total: an unknown key MUST return a default, never a panic. | this spec section 3 | `ambre_prose::logic::document::mark::tests::an_unknown_key_answers_the_default_and_never_panics`; `::a_header_field_is_read_under_its_own_root` | none | verified |
| `PROSE-008` | `INV` | A mark value MUST be encoded as a canonical string: a value under a numeric key of section 3 in `f32::to_string()` form, and every other key's value as the user wrote it. | this spec section 3 | `ambre_prose::logic::document::mark::tests::two_peers_spell_one_size_the_same_way`; `ambre_prose::logic::document::mark::tests::a_textual_value_that_reads_as_a_number_is_left_alone`; `ambre_prose::logic::marks::tests::a_size_reaches_the_document_in_its_canonical_spelling` | none | verified |
| `PROSE-091` | `CONC` | Two peers writing the same mark value MUST produce the same bytes, so the merge holds one value rather than a choice between two spellings. | this spec section 3; this spec section 6 | `ambre_prose::logic::convergence_tests::two_peers_writing_one_size_merge_to_one_value` | none | verified |
| `PROSE-030` | `INV` | A block's paragraph style MUST be stored one key per property. | this spec section 3; architecture section 2.D | `ambre_prose::logic::document::tests::an_unset_property_is_the_absence_of_its_key` -- it reads one written key back and the eight others absent | none | verified |
| `PROSE-092` | `CONC` | Two concurrent edits to two different paragraph-style properties MUST both survive: neither MUST clobber the other. | this spec section 3; architecture section 2.D | `ambre_prose::logic::convergence_tests::two_peers_setting_two_paragraph_properties_lose_neither` | none | verified |
| `PROSE-093` | `INV` | `styles` MUST hold the user's own styles alone: the ten built-in names MUST NOT be stored. | this spec section 5 | structural -- `ambre_prose` opens `styles` and writes no entry into it: the ten names are the compiled enum `ambre_prose::logic::document::BuiltInStyle`; `ambre_prose::logic::document::tests::the_built_in_style_names_are_not_user_styles` | none | verified |
| `PROSE-031` | `INV` | An `annots` entry MUST declare its kind in one field of one type; a reader MUST NOT infer the kind from the presence of another field. | this spec section 3 | `ambre_prose::logic::notes::tests::an_entry_is_a_note_by_its_declared_kind_and_by_nothing_else` | none | verified |
| `PROSE-096` | `INV` | An unset property MUST be the absence of its key; no container MUST carry a "cleared" marker. | this spec section 3 | structural -- `ambre_prose::logic::document::write_paragraph_style` writes the properties the caller named and no other key, and `ambre_prose::logic::document::read_paragraph_style` reads an absent key as an unset property rather than a cleared one; `ambre_prose::logic::document::tests::an_unset_property_is_the_absence_of_its_key` | none | verified |
| `PROSE-032` | `INV` | `meta.page.orientation` MUST agree with `width_mm` and `height_mm`; a document whose orientation contradicts its two dimensions MUST NOT be written. | this spec section 3 | `ambre_prose::logic::document::tests::a_portrait_page_wider_than_it_is_tall_is_refused`; structural -- `ambre_prose::logic::document::write_page_format` is the one path that writes the three keys, and it writes them together | none | verified |
| `PROSE-160` | `INV` | A stored page whose margins leave a content box under the content floor MUST read as the default page, or as the page of the part before for a section break. | this spec section 3; `ambre-spec-budgets.md section 6`; `PROSE-032` | `ambre_prose::logic::document::tests::a_page_whose_content_box_passes_under_the_floor_reads_the_default` -- a page under the floor reads the default, and one that meets the floor reads as stored; `ambre_prose::logic::sections::tests::a_part_with_no_room_for_text_reads_the_page_before`; `ambre_prose::logic::bands::tests::a_page_with_no_room_for_text_is_refused_and_writes_nothing` -- a box of 8 mm is never written | none | verified |
| `PROSE-144` | `INV` | A page write MUST be refused when its margins leave no content width or no content height, or when a length is not a finite positive number. | this spec section 3; `PROSE-032` | `ambre_prose::logic::bands::tests::a_page_with_no_room_for_text_is_refused_and_writes_nothing` -- margins that fill the page, a negative margin, a length that is not a number and a page of no width each write nothing | none | verified |
| `PROSE-145` | `CONC` | Two peers that change the page format at once MUST converge on one page whose orientation agrees with its two dimensions. | this spec section 3; `PROSE-032` | `ambre_prose::logic::convergence_tests::two_peers_setting_the_page_at_once_converge_on_one_agreeing_page` -- one peer turns the page landscape while the other, ahead on its clock, sets a tall page, and both end on one page whose stored orientation agrees with its dimensions | none | verified |
| `PROSE-027` | `INV` | A document MUST hold at least one root body block: an empty `blocks` tree is invalid. | this spec section 4 | `ambre_prose::logic::text::tests::a_deletion_that_empties_the_tree_keeps_one_block`; `ambre_prose::logic::tests::a_fresh_document_holds_one_paragraph_and_a_version` | none | verified |
| `PROSE-094` | `CONC` | Two peers concurrently emptying the tree MUST converge on one block: each grows one, and the merge MUST keep the grown block whose `TreeID` sorts first. | this spec section 4; this spec section 6 | `ambre_prose::logic::convergence_tests::two_peers_emptying_the_tree_converge_on_one_block` | none | verified |
| `PROSE-201` | `CONC` | Of the blocks written in the place of one gone block, every reader MUST keep the one whose `TreeID` sorts first. | this spec section 3; `ambre-spec-versions.md section 3` | `ambre_prose::logic::versions::tests::a_paragraph_two_members_bring_back_shows_once`; `::a_swept_paragraph_comes_back` -- the block names the one it replaces, and the reference to it follows | none | verified |
| `PROSE-095` | `INV` | A converged document MUST hold only the parentages section 4 declares. | this spec section 4 | `ambre_prose::logic::convergence_tests::a_converged_document_holds_only_the_parentages_the_format_declares`; `ambre_prose::logic::blocks::tests::a_table_row_is_refused_at_the_root`; `::a_block_moved_under_its_own_descendant_is_refused`; `::an_insert_after_a_table_row_does_not_land_a_paragraph_under_the_table`; `::a_move_after_a_table_row_does_not_land_a_paragraph_under_the_table` | none | verified |
| `PROSE-028` | `INV` | A Prose document MUST carry `meta.schema_version`. | architecture section 2.D; this spec section 7 | `ambre_prose::logic::document::schema::tests::a_new_document_carries_the_current_version`; `ambre_prose::logic::tests::a_fresh_document_holds_one_paragraph_and_a_version` | none | verified |
| `PROSE-097` | `INV` | A document whose `schema_version` exceeds the compiled `SCHEMA_VERSION` MUST be refused whole. | architecture section 2.D; this spec section 7 | `ambre_prose::logic::document::schema::tests::a_document_a_newer_client_wrote_is_refused_whole`; `ambre_prose::logic::tests::a_document_a_newer_client_wrote_leaves_this_one_untouched` | none | verified |
| `PROSE-150` | `INV` | A block MUST store its tab stops one entry per stop, in a mergeable map keyed by the position in twentieths of a point. | this spec section 3; this spec section 6 | structural -- `ambre_prose::logic::document::write_tab_stop` writes one key per stop through `ensure_mergeable_map`, and `ambre_prose::logic::document::read_tab_stops` reads the keys back; `ambre_prose::logic::schema_shape::the_shape_a_build_writes_is_the_shape_frozen_for_its_version` | none | verified |
| `PROSE-151` | `CONC` | Two peers placing stops at two positions of one paragraph MUST both keep both stops, the map created by neither before. | this spec section 3; this spec section 6 | `ambre_prose::logic::convergence_tests::two_peers_placing_two_stops_keep_both` | none | verified |
| `PROSE-152` | `CONC` | Two peers placing a stop at one position MUST converge on one stop, the same on both. | this spec section 3 | `ambre_prose::logic::convergence_tests::two_peers_placing_at_one_position_converge_on_one_stop` | none | verified |
| `PROSE-153` | `INV` | The step from version 2 to version 3 MUST NOT set a tab stop on any block. | this spec section 7 | `ambre_prose::logic::document::schema::tests::an_older_document_opens_with_no_tab_stop_on_any_block` | none | verified |
| `PROSE-161` | `INV` | The step from version 3 to version 4 MUST NOT set a character style on any run. | this spec section 7 | `ambre_prose::logic::document::schema::tests::an_older_document_opens_with_no_character_style_on_any_run` | none | verified |
| `PROSE-172` | `INV` | A block MUST store its drop cap one key per field: its place, its lines, its font and its distance. | this spec section 3; `features/ambre-spec-prose-drop-caps.md` section 3 | structural -- `ambre_prose::logic::document::drop_cap::write_drop_cap` writes one key per field and `::read_drop_cap` reads them back; `ambre_prose::logic::document::drop_cap::tests::a_drop_cap_reads_back_as_it_was_written`; `ambre_prose::logic::convergence_tests::two_peers_setting_two_fields_of_one_drop_cap_keep_both`; `::two_peers_placing_one_drop_cap_two_ways_converge`; `ambre_prose::logic::schema_shape_tests::the_shape_a_build_writes_is_the_shape_frozen_for_its_version` | none | verified |
| `PROSE-173` | `INV` | The step from version 5 to version 6 MUST NOT set a drop cap on any block. | this spec section 7 | `ambre_prose::logic::document::schema::tests::an_older_document_opens_with_no_drop_cap_on_any_block` | none | verified |
| `PROSE-162` | `INV` | A read of the `styles` root MUST take at most the named-styles row of `ambre-spec-budgets.md` section 6, the first ids alone, and only the formatting keys of a style whose value its grammar accepts within that row. | this spec section 3; `ambre-spec-budgets.md` section 6 | `ambre_prose::logic::document::sheet::tests::a_sheet_reads_a_bounded_set_of_styles_and_marks` -- past the count, an unknown key, an anchor, a bad colour and a long family all read as absent | none | verified |
| `PROSE-180` | `INV` | A part of the document MUST take each setting its break does not store from the part before. | this spec section 5 | `ambre_prose::logic::sections::tests::a_part_starts_as_the_part_before` | none | verified |
| `PROSE-200` | `INV` | A section break a user sets MUST store a copy of the page of the part it splits. | this spec section 5; `PROSE-FEAT-554` | `ambre_prose::logic::sections::tests::a_new_break_copies_the_page_of_the_part_it_splits` | none | verified |
| `PROSE-181` | `INV` | A section break outside the root of the body MUST open no part. | this spec section 4 | `ambre_prose::logic::sections::tests::a_break_out_of_the_body_opens_no_part` -- a break in a cell, a list item, a band and a note, kept by the document and never laid out; `ambre_prose::logic::sections::tests::a_break_a_peer_moves_into_a_list_closes_its_part` | none | verified |
| `PROSE-182` | `CONC` | Two peers that write the header of one part at once MUST keep both texts. | this spec section 5; `PROSE-002` | `ambre_prose::logic::sections::tests::two_members_write_the_header_of_one_part` | none | verified |
| `PROSE-183` | `CONC` | Two peers that change two settings of one part at once MUST keep both. | this spec section 5 | `ambre_prose::logic::sections::tests::two_settings_of_one_part_both_land` -- and of two sheets, one stays whole | none | verified |
| `PROSE-184` | `CONC` | A break one peer deletes while another edits it MUST come back with the edit when the deletion is undone. | this spec section 5; `PROSE-122` | `ambre_prose::logic::sections::tests::a_deleted_break_comes_back_with_the_page_another_set` | none | verified |
| `PROSE-185` | `CONC` | Two peers that insert a break at one place MUST converge on two parts in one order. | this spec section 5 | `ambre_prose::logic::sections::tests::two_breaks_at_one_place_open_two_parts` | none | verified |
| `PROSE-186` | `INV` | A picture whose `wr` this build does not know MUST read as alone on its lines, the document unchanged. | this spec section 3 | `ambre_prose::logic::pictures::tests::an_unknown_wrap_reads_as_alone_and_is_kept` | none | verified |
| `PROSE-187` | `INV` | A `wd` outside 0 to 72 points MUST read as 8.5 points. | this spec section 3 | `ambre_prose::logic::pictures::tests::an_unknown_wrap_reads_as_alone_and_is_kept` -- a command that names one is refused | none | verified |
| `PROSE-188` | `INV` | An `ns` outside 0 to 9,999 MUST read as the nearest of the two. | this spec section 3 | `ambre_prose::logic::sections::tests::the_first_number_of_a_part_is_held_to_its_bounds` | none | verified |
| `PROSE-189` | `INV` | A part that draws the bands of the part before MUST keep its own. | this spec section 5 | `ambre_prose::logic::sections::tests::the_bands_of_a_part_survive_the_switch` | none | verified |
| `PROSE-191` | `INV` | No count, search, check of the spelling or export MUST read the text of a band no part draws. | this spec section 5; `PROSE-182` | `ambre_prose::logic::sections::tests::the_bands_of_a_deleted_break_are_read_by_nothing` -- the bands of a deleted break, which an undo brings back | none | verified |
| `PROSE-146` | `INV` | The step from version 1 to version 2 MUST NOT change the style any block of the document resolves to. | this spec section 7; `PROSE-UI-266` | `ambre_prose::logic::document::schema::tests::an_older_document_opens_with_every_block_resolved_as_before` -- the styled document a version 1 build wrote, frozen in `fixtures/frozen/prose/`, opens at version 2 and resolves each run as the same generator does under version 2, every heading in the body font; `ambre_prose::logic::schema_shape::version_2_adds_the_optional_heading_font_and_moves_no_other_line` -- the frozen v2 shape is the v1 shape and one line, and a fresh document leaves the key absent | none | verified |

* **Budget.** none: a format has no operation to budget. What opening, shaping and paginating a
  document costs is a row of `ambre-spec-budgets.md`, cited by the document that owns it.
* **Boundary.** none: the containers this table declares reach the relay as ciphertext alone
  (`ZK-001`), and an image node holds a content hash, never the pixels
  (`features/ambre-spec-prose-images.md`).
* **Verification.** 51 `verified`. The bump obligation splits in two. A key or a type moving is red
  against the frozen shape, which a CI gate holds append-only. A meaning moving under an unchanged
  key is red against the frozen reading (`SCHEMA-017`). The convergence rows each run a two-peer
  test.
  * The two annotation rows are held by the footnote, the first entry a command writes.

---

## 2. IDENTITY

Four identities and one composite key. Prose mints one of the four: Loro mints the block's, the user
names the style's, and the blob's own bytes decide the image's.

* A block is identified by the `TreeID` Loro mints for the tree node (`PROSE-085`). It is stable
  through `move_to`, so an indent, a reorder and a move into a table cell all keep it
  (`PROSE-086`). The command plane carries the same pair under `BlockId`, so the plane names no
  CRDT type (`features/ambre-spec-prose-engine.md section 3`).
* A user's deletion hides a block rather than removing it (`PROSE-118`). Loro would recreate a
  removed node under a new `TreeID` on undo, and the body and every reference would keep naming
  the old one. The hidden block and its subtree read as gone (`PROSE-119`). An undo drops the
  marker, and the block comes back with its identity and its body (`PROSE-120`).
* A hidden block is never removed while the session that hid it runs, since only that session's
  undo can restore it (`PROSE-121`). A compaction's snapshot triggers the pass. The client
  removes for good each hidden block whose session reads as ended, with its subtree and bodies. The
  removal is a delta of the client's session, sent after the snapshot, and never a step of its undo.
* A session runs when it is the client's own, or when the user the registry names for it has a
  session open here. Each session sends a presence sample once the document is ready, and answers
  each newcomer once, so a silent one is known. A user leaves on the relay's word alone
  (`PRESENCE-014`), which waits for the last of that user's sessions (`PRESENCE-015`).
* A block's body is a **root** Text container whose name joins the tag `t` and the tree id with `:`
  -- `"t:{tree_id}"`. A `TreeID` renders as two decimal numbers joined by `@`, so it cannot contain
  the separator (`PROSE-088`).
* An annotation -- a comment, a suggestion, a footnote -- is identified by a `Uuid` minted by the
  peer that creates it. The mark that anchors it carries that id as its String value
  (`PROSE-087`).
* A style is identified by its `style_id`, a name. The ten built-in names are not stored.
* An image is identified by the address the media flow gives its plaintext blob: a hash keyed by
  the document key (`SYNC-050`). It is also the blob's key into the media flow of `architecture
  section 2.D`.

The tree id and the body-key convention are decisions, with their rejected alternatives in
section 6. `crates/ambre-prose` holds the first two.

---

## 3. CONTAINERS

`State` is `built` when the container exists in `crates/ambre-prose/src/`, `design` when this schema
declares it and no code writes it yet. `LWW` names the unit at which two
concurrent writers race: the last writer takes that whole unit. A nested container carries its path;
the leaf is the name the code will use. `Owning feature` names the feature that states the rules of
the container, `--` where no feature does.

| Container | Loro type | Key | Value | LWW unit | Owning feature | State |
|---|---|---|---|---|---|---|
| `meta` | Map | `schema_version`, `created_at`, `updated_at`, `locale`, `pageless`, `different_first_page` | `u32`, `u64` and `u64` as Unix milliseconds, a BCP 47 tag, `bool`, `bool` | the key | -- (foundation; this spec section 7) | built |
| `meta/page` | Map | `orientation`, `width_mm`, `height_mm`, `margin_top_mm`, `margin_bottom_mm`, `margin_left_mm`, `margin_right_mm` | `"portrait"` or `"landscape"` (`PROSE-032`), and `f32` for the six | the key | pagination | built |
| `meta/defaults` | Map | `font_family`, `font_size_pt`, `line_height`, `heading_font_family` | the picker's label, resolved through `registered_face`; `f32` points; `f32` multiple; the picker's label, absent when the headings follow the body font | the key | inline-styles | built |
| `meta/header`, `meta/footer` | Map | `enabled`, `block_id`, `align` | `bool`, String, String | the key | headers-footers | built |
| `meta/header_first`, `meta/footer_first` | Map | `block_id` | String | the key | headers-footers | built |
| `meta/line_numbers` | Map | `enabled`, `start`, `step`, `restart_each_page` | `bool`, `u32`, `u32`, `bool` | the key | -- (deferred; section 5) | design |
| `versions` | Map | the identifier of a version | one map per version: `at`, `kind`, `frontier`, `name`, `author`, `gone` | the field | -- (foundation; `ambre-spec-versions.md`) | built |
| `blocks` | MovableTree | a `TreeID`, minted by the tree | one block node map | tree order and parentage, no LWW | -- (structure; section 4) | built |
| `blocks/{id}` | Map | a field name, per the table below | per field | the field | per block type, below | built |
| `blocks/{id}/a` | Map | an attribute name, per block type | per attribute | the attribute | per block type, below | built |
| `t:{tree_id}` | Text | -- | one leaf block's body | none: char-CRDT | text-editing | built |
| `styles` | Map | `style_id` | one style map | the style entry | inline-styles | built |
| `styles/{id}` | Map, mergeable | `n` (String, the name), `k` (`u8`: 0 paragraph, 1 character), `p` (String, the `based_on` parent: a key of `styles` or a built-in name), `o` (String, the built-in name the style takes the place of), `r` (a mergeable map of mark keys, each value in the grammar of its mark), and the nine paragraph fields under the names of the block node map. From version 8: `gn` (String, the peer id of the session that deleted the style; absent on a live style), `nx` (String, the next style: a key of `styles` or a built-in name), and `ls` and `lo` (the numbering, in the grammar of the ListItem attributes) | per field | the field | inline-styles, style-management | built |
| `annots` | Map | a `Uuid` | one annotation map | the entry | comments, track-changes, footnotes | built |
| `annots/{id}` | Map | a field name, per the table below | per field | the field | comments, track-changes, footnotes | built |
| `annots/{id}/replies` | List | position | one reply map | list order, no LWW | comments | built |
| `annots/{id}/replies/{n}` | Map | `id`, `author`, `user_id`, `created_at`, `edited_at` | String, String, String, `i64`, `i64` | the key | comments | built |
| `annots/{id}/replies/{n}/text` | Text | -- | a reply's body | none: char-CRDT | comments | built |
| `bibliography` | Map | `source_id` | one map of CSL fields | the source entry | -- (deferred; section 5) | design |

**The block node map, field by field.** `Kinds` names the block types that carry the field. The ten
paragraph-style fields sit flat in the node map, one key each (`PROSE-030`), beside the three the
block always carries.

| Field | Type | Holds | Kinds | State |
|---|---|---|---|---|
| `t` | `u8` | the block type discriminant, per the table below | every | built |
| `s` | String | the `style_id`: a key in `styles`, or one of the ten built-in names -- `body`, `heading-1` to `heading-6`, `code`, `quote`, `list`; absent means the type's own built-in | every | built |
| `a` | Map | the type-specific attributes; absent means the type has none | the types below | built |
| `hb` | `bool` | that the block holds a header or a footer, named by `meta`; kept out of the body flow (`PROSE-006`) | Paragraph, at the root | built |
| `nb` | `bool` | that the block holds a footnote's text, named by the note's entry; kept out of the body flow (`PROSE-FEAT-305`) | Paragraph, at the root | built |
| `gn` | String | that a user deleted the block: the Loro peer id of the session that did, in decimal; absent on every live block (`PROSE-118`, `PROSE-122`) | every | built |
| `rg` | `bool` | that a peer grew this block for want of any root block, and not the author; absent on every block the author asked for (`PROSE-094`) | Paragraph, at the root | built |
| `rp` | String | the `TreeID` of the block this one was written in the place of, by a restore; absent on every other block (`PROSE-201`) -- from version 12 | every | built |
| `align` | `u8` | left, center, right or justify | every text block | built |
| `indent_first`, `indent_left`, `indent_right` | `f32` | the three indents, in points | every text block | built |
| `space_before`, `space_after` | `f32` | the vertical margins, in points, before collapse | every text block | built |
| `line_height` | Map | the mode (multiple, exact, at least) and its value | every text block | built |
| `keep_together`, `keep_with_next` | `bool` | the two pagination constraints | every text block | built |
| `close_gap` | `bool` | that the block adds no space toward a neighbour of its own style (`PROSE-UI-752`); absent means what its style says | every text block | built |
| `tb` | Map, mergeable | the tab stops: one key per stop, its position in twentieths of a point in decimal, and an `i64` value, the alignment (0 left, 1 centred, 2 right, 3 decimal) plus four times the leader (0 none, 1 dotted, 2 dashed, 3 line); absent means no stop (`PROSE-150`) | every text block | built |
| `dc`, `dcl`, `dcf`, `dcd` | `u8`, `u8`, String, `f32` | the drop cap: its place (1 dropped, 2 in the margin), the lines it spans, the family of its letter and its distance from the text in points; an absent `dc` means none (`PROSE-172`) | every text block | built |

**The block types, and the attributes each one carries.** `t` is the discriminant; a type with no
attribute carries no `a` map.

| Block type | `t` | `a` keys |
|---|---|---|
| Paragraph | 0 | -- |
| Heading | 1 | `level` (`u8`, `1..=6`) |
| ListItem | 2 | `ls` (`u8`: 0 bullet, 1 ordered, 2 todo), `lo` (`u8` when `ls` is 1: 0 decimal, 1 lower alpha, 2 upper alpha, 3 lower roman, 4 upper roman), `tc` (`bool` when `ls` is 2) |
| Table | 3 | `col_widths` (a list of `f32`, one per column), `merged` (a map keyed on the anchor `TreeID`, each entry a map of `e`, the extent `TreeID`, and `n`, the Lamport stamp of the merge), `ta` (`u8`, the place: 0 left, 1 centre, 2 right), `hr` (`u8`, the count of header rows) |
| TableRow | 4 | `rh` (`f32`, the height the row keeps at least, in points), `rw` (`bool`, the row moves to the next page whole); only an import writes them (`PROSE-IO-171`, `PROSE-IO-172`) |
| TableCell | 5 | `bg` (`"#rrggbb"`), `bt`, `bb`, `bl`, `br` (`f32`, the four border widths), `bc` (`"#rrggbb"`, the border colour), `pad` (`f32`), `va` (`u8`: 0 top, 1 middle, 2 bottom), `et`, `eb`, `el`, `er` (one string per edge: its width, its line and its colour, from version 7, `features/ambre-spec-prose-table-configuration.md section 3`) |
| CodeBlock | 6 | `lang` (String) |
| Image | 7 | `content_hash` (String, the media address), `alt` (String), `w`, `h` (`i64`, the display size in page pixels, never the native one), `align` (`i64`: 0 block, 1 left, 2 right, 3 centre), `caption` (String). From version 10, `wr` (`"side"`, the text runs beside it, on the side `align` leaves; absent, alone on its lines) and `wd` (`f32`, its distance from the text, in points) |
| PageBreak | 8 | -- |
| HRule | 9 | -- |
| Toc | 10 | `max_level` (`u8`, `1..=6`), `numbered` (`bool`) |
| SectionBreak | 11, from version 10 | `sheet` (String, the two sides in millimetres, as `297x210`), `mt`, `mb`, `ml`, `mr` (`f32`, the margins in millimetres), `ob` (`bool`, the part draws its own bands), `fp` (`bool`, and its first page has a pair of its own), `ns` (`i64`, the number of its first page), `header`, `footer`, `header_first`, `footer_first` (one mergeable map each, with the keys of `meta/header`) |

**The inline mark registry.** A mark's key, the grammar of its String value, and the expansion an
adjacent insertion gets. `ExpandType` is read from the key alone, and the last row is why the
function is total (`PROSE-007`).

| Mark key | Value | `ExpandType` | Owning feature |
|---|---|---|---|
| `b`, `i`, `u`, `s`, `sup`, `sub`, `c` | none: the key's presence is the value | `After` | inline-styles |
| `rg` | none: the key's presence is the value -- the regular weight over a bold style, which a `b` on the same text overrides (`PROSE-IO-161`, `PROSE-FEAT-544`) | `After` | import-export, inline-styles |
| `ni`, `nu`, `ns` | none: the key's presence is the value -- from version 11, upright over an italic style, no underline and no strike-through over a style that draws one. An `i`, a `u` or an `s` on the same text overrides it (`PROSE-FEAT-544`) | `After` | import-export, inline-styles |
| `cp` | none: the key's presence is the value -- capitals drawn over the text as typed, which stays as typed (`PROSE-IO-164`) | `After` | import-export |
| `a` | the URL | `None` | inline-styles |
| `fg`, `bg` | `"#rrggbb"`, or `"#rrggbbaa"` when the alpha is not opaque | `After` | inline-styles |
| `fs` | the size in points: base 10, `.` separator, no exponent, no trailing zero, no unit -- `"11"` and `"11.5"`, never `"11.0pt"` (`PROSE-008`) | `After` | inline-styles |
| `ff` | the family name, as the picker labels it | `After` | inline-styles |
| `cs` | the key of a character style in `styles` | `After` | inline-styles |
| `cm:{id}` | the thread's `Uuid` into `annots`, one key per thread so two threads over one character never share a value | `None` | comments |
| `si:{id}`, `sd:{id}` | the suggestion's `Uuid` into `annots`, a suggested insertion and a suggested deletion, one key per suggestion so a span can carry both | `None` | track-changes |
| `fn` | a `Uuid` into `annots`, laid on one U+FFFC the insert writes | `None` | footnotes |
| `ref` | the hex of a postcard record: the target `TreeID` and the reference kind; or, from version 10, `n` then the hex of a record that holds the `Uuid` of a note in place of the `TreeID` (`PROSE-FEAT-513`). Laid on one U+FFFC the insert writes | `None` | cross-references |
| `f:pn`, `f:pc`, `f:dt`, `f:ti` | the key is the field -- the page number, the page count, `meta.updated_at`, the name of the document, which the document does not hold (`PROSE-FEAT-487`); `f:dt` holds its format, `short`, `long` or `iso` | `None` | headers-footers |
| any other key | -- | `After` | -- |

**The annotation entry, field by field.** `Kinds` names the annotation kinds that carry the field.

| Field | Type | Holds | Kinds | State |
|---|---|---|---|---|
| `kind` | String | the kind, which every entry names: `"footnote"`, `"comment"` or `"suggestion"` today. No kind is read from an absent field (`PROSE-031`) | every kind | built |
| `anchor_block` | String | the `TreeID` of the annotated block, a cache of where the live mark sits | comment | built |
| `anchor_start`, `anchor_end` | `i64` | the cached span, in the block's own offsets | comment | built |
| `resolved` | `bool` | whether the thread is closed | comment | built |
| `author` | String | the self-asserted display name, stamped by the local session | suggestion | built |
| `user_id` | String | the canonical `Id<User>` of the author, from the session identity. Ownership is read from it | suggestion | built |
| `replies` | List | the thread, the opening comment first. A comment's author is the one its opening reply names | comment | built |
| `block_id` | String | the `TreeID` of the block holding the note's text (`PROSE-FEAT-305`) | footnote | built |
| `name`, `block_id`, `range` | -- | the deferred bookmark fields | bookmark | design |

**Absence is a value** (`PROSE-096`). No `s` key means the block type's built-in style. No `a` map
means the type carries no attribute. No mark on a range means the cascade decides. An empty
`annots` map means no comment, no suggestion and no footnote. No container carries a "cleared" marker.

---

## 4. HIERARCHY

* `LoroDoc` root
  * `meta`
    * `page`, `defaults`, `header`, `header_first`, `footer`, `footer_first`, `line_numbers`
  * `blocks`
    * per block, keyed by the `TreeID`: the type, the style id and the nine paragraph-style keys
      * the tab stop map `tb`, and `a` where the type carries attributes
  * one `t:{tree_id}` per leaf block, at the root
  * `styles`
    * per custom style, keyed by `style_id`: the paragraph-style keys it overrides
  * `annots`
    * per annotation, keyed by `Uuid`: the kind, the anchor cache, the authorship, and the
      `block_id` of a footnote's text
      * per reply: the author, the stamp, and `text`
  * `bibliography`

**What may nest under what.** The tree is not free. A reader of a converged document meets only
these parentages, and the feature that inserts a block is what refuses the rest (section 8).

| Parent | Allowed children |
|---|---|
| the root | Paragraph, Heading, ListItem, Table, CodeBlock, Image, PageBreak, SectionBreak, HRule, Toc |
| Table | TableRow |
| TableRow | TableCell |
| TableCell | Paragraph, Heading, ListItem |
| ListItem | ListItem, and Paragraph as the degenerate case |
| every other type | -- : a leaf |

The root body tree is never empty (`PROSE-027`), and only these parentages survive a merge
(`PROSE-095`). A `TableCell` or a `ListItem` emptying to zero
children follows its own type's rule, which is the tables and lists features'.

---

## 5. CONTAINER NOTES

Only where a schema decision needs a reason. 40 words each.

* **`meta`.** `schema_version` is declared here and by nothing else in this application: no key, no
  command and no rule required it before `PROSE-028`. `pageless` and `line_numbers` are deferred
  designs whose register is named so the version rule already covers them.
* **`meta/defaults.heading_font_family`.** Optional on purpose. Absent, each heading takes the body
  font, which is the version 1 rule. So a migrated document moves no heading, and a version 1
  reader of a version 2 delta drops the heading font alone (`PROSE-146`).
* **`blocks`.** One tree holds paragraphs, list items, table rows and cells alike. One lifecycle
  serves every block, and the nesting table is the only structural rule. Depth is read from the
  ancestor chain, never stored.
* **`blocks/{id}.tb`.** Mergeable, so two peers creating the map at once write into one map. Keyed
  by position, so two placements are two keys, and one position holds one stop (`PROSE-151`,
  `PROSE-152`).
* **`blocks/{id}.rg`.** Loro refuses to raise a tombstone, so a peer meeting an empty tree grows a
  paragraph. The marker tells a grown paragraph from an authored one, and every peer drops the
  surplus alike (`PROSE-094`).
* **A section break.** It stores what its part changes, one key per setting (`PROSE-183`). A new
  break stores the page it splits (`PROSE-200`). A switch off keeps the bands of the part
  (`PROSE-189`).
* **`t:{tree_id}`.** A root container per leaf block, addressed by name rather than nested in the
  node map. Loro's text is opened from the document, not from a map entry. Deleting a block leaves
  its text container behind, and nothing reclaims it.
* **`styles`.** Only the user's custom styles (`PROSE-093`). The ten built-ins, `quote` among
  them, are compiled in. A document written by an older client renders them from the client
  rather than from stale copies of its own.
* **`annots`.** One map for comments, suggestions and footnotes, because all three are reached the
  same way: a mark carrying an id. The cost is the discriminant of `PROSE-031`.
* **`annots/{id}/replies`.** A list, so order is the list's and no reply carries an index two peers
  could race for. `created_at` is display only. `edited_at`
  is absent until its author corrects the reply (`PROSE-FEAT-514`).
* **`bibliography`, `meta/line_numbers`.** Declared and unwritten: two
  deferred designs whose containers are named here so a later one cannot mint a rival shape.

---

## 6. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| Body text in a `LoroText` per leaf block | a `LoroMap` key | LWW on the whole body, so one of two authors typing in the same paragraph loses their sentence, the defect `ambre-spec-toile-schema.md section 1` records as `TOILE-030`. Fugue converges two insertions at the same position without interleaving, and keeps a cursor stable across a remote change, which is the whole of collaborative editing (`PROSE-002`) |
| Body text in a `LoroText` per leaf block | a `LoroList` of characters | it is convergent, but marks are native to the text container and would have to be rebuilt on top. Fugue converges two insertions at the same position without interleaving, and keeps a cursor stable across a remote change, which is the whole of collaborative editing (`PROSE-002`) |
| Loro's own `TreeID` as the block identity | a minted `"{peer}_{counter}"` string, as Trame and Toile carry | it is a second identity to keep in step with the one the tree mints anyway, and two ids to migrate the day either shape changes. The tree already mints an id that survives `move_to`, so a move, an indent and a regroup keep every reference: a comment anchor, a cross reference target, a header block id |
| The block hierarchy in a `LoroTree` | a flat `LoroList` of blocks | a move is a delete plus an insert, which mints a new identity and breaks every reference to the block. A move as one operation keeps the node's id, so nesting a list item costs no recreation and orphans no reference |
| A block's body keyed `"t:{tree_id}"` at the root | nesting the text inside the node map | it is one more container per block on the merge path, for an address the code never needs. The body is opened from the document by name, which is how Loro addresses a text container, and the tag keeps the block namespace out of every other root's |
| The block that re-grows an emptied tree is grown per peer and marked | raising the tombstoned block whose `TreeID` sorts first | Loro refuses it: a deleted node is moved under the deleted root and `mov` will not take it back out, so no peer can raise what the deletion tombstoned. Each peer grows a paragraph instead, marks it, and every peer then drops all but the marked paragraph whose `TreeID` sorts first. The choice reads the document alone, so two peers reach one tree (`PROSE-094`) |
| Depth derived from the ancestor chain, never stored | a `depth` field on the list item | it is correct until two peers indent the same item, and silently wrong afterwards. A stored depth is a second truth that a concurrent move puts out of step with the tree, and the tree is the one both peers converge on (`PROSE-005`) |
| Inline styles as marks on the text | a `LoroTree` of styled spans | overlapping ranges are not a tree, so bold across a link would need a node split the document never asked for. A mark spans a range and may overlap another, which is what a formatted document is |
| Every mark value a String, in a canonical form | a typed value per mark key | it is a second grammar per key, and `11` against `11.0` race as two distinct values. One value type across every key keeps the mark API single, and a canonical rendering makes two peers writing the same size produce the same bytes rather than two values LWW must choose between (`PROSE-008`) |
| A paragraph style stored one key per property | one binary register per block | it is the cross-app pattern of `architecture section 2.D` -- correct for a fill racing a stroke, and here it turns two unrelated edits into one loss. The properties are independent scalars with no atomicity between them, so per-key LWW lets two peers change the alignment and the spacing at once and lose neither (`PROSE-030`); a whole-blob register would also have no field to fall back to but the type default |
| The tab stops in a mergeable map keyed by position | a map minted by `insert_container` | two peers placing the first stop of a paragraph at once each mint a map, and the key keeps one: the other stop is lost. A mergeable child has one id on every peer, so both placements land in it (`PROSE-151`) |
| The tab stops in a mergeable map keyed by position | a list of stops | a concurrent placement and a move each rewrite the list, and the merge interleaves or drops them. A key per position makes a placement one key and a move a delete and a set |
| One `annots` map for every annotation kind | one container per kind | it is three roots to seed, and a mark key that must agree with the root it points into. A comment, a suggestion and a footnote are all reached by a mark carrying a `Uuid`, so one map is one lookup and the marks are what separate the kinds |
| No media register: the image node carries the hash | Toile's `media` map | it stores the native size and an inline thumbnail, and a Prose page paints the blob or a placeholder, so the thumbnail has no surface and the native size no reader. A Prose image has one display size and one alt text, both the block's own, and the blob is content-addressed out of band |
| The header and the footer as ordinary blocks, addressed by a `TreeID` in `meta` | a nested content command carrying the header's own edits | it is a second editing surface, and a command that must be recursive to carry a mark. Every text command already targets a block id, so a header is edited by the machinery the body uses and inherits its marks and its cascade (`PROSE-006`) |
| The list style as a discriminant, never a flag | `ordered` as a boolean | it can encode neither a todo item nor lower-roman numbering, so a second key would follow within one release. Four ordered renderings and a checkbox are five values, and the ordinal a reader sees comes from that one key |
| A break opens its part, and the first part is the document's (`PROSE-180`) | a break that closes its part, as Word stores it | a deletion would give the text before the break the format of the text after it. A part whose break goes joins the part before, and takes its page |
| The bands of a part come with its break | minted when the part takes its own | two peers who switch at once each mint a header, and one text is lost (`PROSE-182`) |
| The sheet of a part is one value | a key for the orientation, the width and the height | Loro writes no key whose value is unchanged. Two sheets set at once would leave the width of one and the height of the other (`PROSE-183`) |
| No quote block type | `BlockType::Quote` | it is a discriminant carrying no structure of its own. A quote is an indent and a sidebar, which is a paragraph style; adding a type would fork every rule that walks paragraphs |

---

## 7. FORMAT DUTIES

| Duty | Rule | Where |
|---|---|---|
| Version | root `meta`, key `schema_version` (`u32`); absent means 0 | architecture section 2.D; `PROSE-028` |
| Read | equal proceeds, older migrates, newer is refused whole (`SchemaTooNew`) | architecture section 2.D |
| Migration | the chain lives in `ambre-prose`; the foundation owns the protocol, never the semantics. Version 1 is the first layout. The step from 1 to 2 rewrites the register alone, because an absent heading font is the version 1 rule (`PROSE-146`). The step from 2 to 3 rewrites the register alone, because an absent `tb` map lays each tab at the default stops (`PROSE-153`). The step from 3 to 4 rewrites the register alone, because a run with no `cs` mark takes the marks of its paragraph style alone (`PROSE-161`). The step from 5 to 6 rewrites the register alone, because a block with no `dc` key draws no drop cap (`PROSE-173`). The step from 6 to 7 rewrites the register alone, because a cell with no edge pen reads its older widths (`PROSE-FEAT-436`). The step from 7 to 8 rewrites the register alone, because a style with no `gn` is live, and one with no `nx`, `ls` or `lo` names no next style and no list (`PROSE-STYLE-080`). The step from 8 to 9 deletes `meta.title`, because the name of a document is no part of it (`PROSE-FEAT-487`). The step from 9 to 10 rewrites the register alone: a version 9 reference reads as it did, and a reply with no `edited_at` was never corrected (`PROSE-FEAT-514`). A version 9 picture stands alone, and a version 9 document is one part (`PROSE-180`). The step from 10 to 11 rewrites the register alone: a version 10 text turns off no italic and no line of its style (`PROSE-FEAT-544`), and a version 10 block closes no space (`PROSE-UI-752`). The step from 11 to 12 rewrites the register alone: no block of version 11 stands for another (`PROSE-201`) | architecture section 2.D |
| Bump | a key, a value type or the meaning of a value changes: `SCHEMA_VERSION` rises and one named fixture is frozen in the same commit | `SCHEMA-018`; `ambre-spec-schema-version.md` `SCHEMA-017`; `ambre-spec-fixtures.md section 2` |
| Unknown field | a map key no build knows is ignored on read, so a forward-written key is dropped rather than refused; the `ref` mark is the exception, a postcard record that tolerates none, and `PROSE-028` is what stops a stale build reading it | architecture section 2.D |
| Size, ids | a body key is the tag, a separator and a `TreeID`; a document of 300 blocks carries 300 root containers keyed that way | this spec section 2 |
| Size, blobs | an image node holds a hash and a display size; the document never holds pixels | `features/ambre-spec-prose-images.md` |
| Deltas | a remote delta carries no version and applies blind; mixed-version live editing is bounded, not solved | architecture section 2.D |
| Container, file | the `.ambre` envelope has a version of its own, and the two are read the same way on purpose | `ambre-spec-docfile.md section 3`; `features/ambre-spec-prose-import-export.md section 3` |

---

## 8. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| What refuses a Table inside a TableCell, and what a rejected insert reports | `features/ambre-spec-prose-tables.md`; the nesting table of section 4 is the shape, not the guard |
| How a list item's depth and its ordinal are computed | the lists feature; `PROSE-005` |
| Which page a block lands on, and what may not be split | `features/ambre-spec-prose-pagination.md`: `PROSE-010` and the constraint order |
| How four cascade levels resolve into one style | the inline-styles feature; `PROSE-FEAT-020` |
| That the mark, not the cached anchor, says where a comment sits | `features/ambre-spec-prose-comments.md`; `PROSE-FEAT-001` |
| What an orphaned comment, suggestion or footnote renders | the comments, track-changes and footnotes features |
| How a content hash becomes pixels, and what a failed download shows | `features/ambre-spec-prose-images.md` |
| That a suggestion accepts and rejects as one unit, whatever its span count | the track-changes feature |
| That undo reverts local operations only | the shared undo model; `ambre-spec-undo.md`, `UNDO-001` |
| That the `LoroDoc` leaves the Logic thread as bytes alone | the engine; `PROSE-001`, `PROSE-003` |
| Who may write, and what the server enforces | architecture section 2.D; `ambre-spec-server.md` |
