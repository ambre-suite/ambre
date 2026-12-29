# AMBRE -- SPEC: TOILE CRDT SCHEMA
**Type:** Schema (persistence format, one document per application)

> The persisted shape of a Toile board: every Loro container, its key, its value, and the
> granularity at which two peers race. It owns identity, keys, merge granularity and the convergence
> properties that follow from that shape. It owns no gesture, no permission and no event.

---

## 0. SCOPE, AND THE MENTION RULE

A schema decision is often justified by an action. An element identity survives a move, a reorder
and a regroup, and its `{peer}_{counter}` shape answers concurrent minting. So an action appears
here as a **cause**, never as a **rule**.

| Position | Actions | Why |
|---|---|---|
| Container table (section 3), hierarchy (section 4) | forbidden | pure format |
| Container note (section 5), `Rationale` of a decision (section 6) | allowed, as a cause | the reason is the action |
| An invariant statement (section 1) | forbidden when it binds an action | "a locked element MUST NOT be moved by a command" belongs to the elements feature |

**Budgets**, each with the destination its overflow takes:

| Cap | Overflow goes to |
|---|---|
| 600 words of prose for the whole document, outside tables and lists | a table, or nothing |
| 40 words for a container note (section 5) | section 6, whose `Rationale` column is not capped |

---

## 1. INVARIANTS

Prefix `TOILE`, shared with the feature documents: one prefix, one numbering, no renumbering.
`TOILE-003` and `TOILE-018` sit here because each states a property of the format, not of the
engine. `TOILE-227` and `TOILE-228` are the halves those two hid. `TOILE-229`, `TOILE-230` and
`TOILE-231` state format rules sections 2, 3 and 7 already lean on and no row carried, and so does
`TOILE-269`. Grammar and status values are normative in `ambre-spec-template.md`.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-003` | `INV` | Element identity MUST be a minted `Id<Element>` carried as a value; a positional or slot key MUST NOT be used. | this spec section 2 | structural -- `Id::<Element>::mint_from` renders the document `PeerID` and a per-session counter (`crates/ambre-toile/src/message/mod.rs`), and every reference (a connector endpoint, a `children` entry, a `layers` entry, a reaction key) carries that string as a value, so no position is a key; `ambre_toile::logic::convergence_tests::copy_does_not_mutate_and_paste_remints_offset` -- a pasted element draws a fresh id; `ambre_toile::logic::convergence_tests::paste_reproduces_selection_on_a_separate_board` -- the minting carried across boards (neither walks a move, which is `TOILE-227`) | none | verified |
| `TOILE-227` | `INV` | A reference to an element MUST still resolve after a move, a reorder and a regroup. | this spec section 2; this spec section 6 | `ambre_toile::logic::convergence_tests::move_translates_bounds` -- it resolves the id after a translate; `ambre_toile::logic::convergence_tests::reorder_to_back_moves_node` -- it reads the `layers` order back after a `mov`, which is the call section 6 rejects the Loro slot id for; `ambre_toile::logic::convergence_tests::group_unions_bounds_and_sits_below_members` -- it resolves the members after they are regrouped | none | verified |
| `TOILE-229` | `INV` | A composite key MUST re-read as the pair it joins: a `layers` entry as tag and id, a reaction key as target, user and kind. | this spec section 2 | structural -- an id is hex and `_`, an `Id<User>` is a hyphenated UUID, so no half can carry the `:` or the `/` the key splits on; `ambre_toile::logic::convergence_tests::reorder_to_back_moves_node` -- it walks the `NodeId` codec both ways; `ambre_toile::logic::convergence_tests::two_peers_converge` -- it compares the reaction count of two peers, which is read by splitting the composite key | none | verified |
| `TOILE-231` | `INV` | Every id in the document MUST render at the fixed width `mint` produces: 25 characters for an id, 27 for a `layers` entry. | this spec section 2; this spec section 7 | `ambre_toile::logic::structure_tests::every_id_the_board_writes_has_the_minted_width` -- the mint at its two extremes, then every key of the element and arrow maps and every `layers` entry of a board holding each kind of id, written by the widest peer a document takes | none | verified |
| `TOILE-269` | `INV` | One session MUST NOT mint two equal ids. | this spec section 2 | `ambre_core::authorship::tests::an_id_counter_ends_at_the_top_and_crosses_the_wire_bare` -- the step past the largest u32 answers no counter; `ambre_toile::logic::state::elements::inner_tests::a_spent_counter_refuses_each_create_and_overwrites_nothing` -- the element that holds the last id keeps its box | none | verified |
| `TOILE-018` | `INV` | Each field of the style of an element or an arrow MUST be a LWW register of its own. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::document::style_keys::tests::each_field_has_a_key_of_its_own` -- one key per field, each value read back to the bit; `ambre_toile::logic::convergence_tests::two_fields_changed_at_once_both_stay` -- on a shape and on an arrow | none | verified |
| `TOILE-228` | `CONC` | Two concurrent writes of one field of a style MUST converge on one of the two values. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::logic::convergence_tests::one_field_written_twice_at_once_keeps_one_value` -- a colour, no colour and the default against another colour; proptest -- `ambre_toile::logic::convergence_tests::two_peers_converge` draws 48 interleavings of edits of each field, on elements and on arrows, and compares the full rendered viewport | none | verified |
| `TOILE-372` | `INV` | A field of a style that no key and no older register states MUST read as the default look of the kind. That look MUST NOT change under one schema version. | this spec section 3, the default look, ruled by the owner on 2026-12-26 | `ambre_toile::logic::document::style_keys::tests::the_default_look_of_each_kind_is_frozen` -- the bytes of the look of each kind, of a shape and a kind of a later build, and of an arrow; `ambre_toile::logic::document::schema::tests::two_peers_migrating_a_version_4_board_keep_both_style_edits`; `ambre_toile::logic::document::style_keys::tests::a_fresh_element_stores_no_key` -- each kind | none | verified |
| `TOILE-373` | `INV` | A write MUST leave no key for a field that reads the same without one. | this spec section 3; `TOILE-230` | `ambre_toile::logic::document::style_keys::tests::a_field_back_at_the_default_loses_its_key`; `ambre_toile::logic::document::style_keys::tests::an_older_register_is_the_base_of_its_fields` -- over the register of an older board | none | verified |
| `TOILE-230` | `INV` | An unset property MUST be the absence of its key; a container MUST NOT carry a "cleared" marker. | this spec section 3 | `ambre_toile::logic::convergence_tests::set_auto_layout_add_change_clear` -- it clears a frame's auto-layout and reads back `None` with the key gone, and the clear of an already-absent key broadcasting nothing, both of which a marker would break; `::a_link_is_set_and_cleared` -- the link key | none | verified |
| `TOILE-027` | `INV` | A Toile document MUST carry `meta.schema_version`. | architecture section 2.D; this spec section 7 | `ambre_toile::logic::document::schema::tests::a_new_board_carries_the_current_version` -- the stamp `schema::stamp` writes inside the scaffolding commit of `from_doc`, alongside the board defaults, so a board carries it before any user edit (the protocol it obeys is `ambre-spec-schema-version.md`) | none | verified |
| `TOILE-326` | `INV` | A rewrite of `meta.schema_version` by an editor MUST NOT close a board to its members, nor part the edits of one from the others. | this spec section 7; `TOILE-027`; `SCHEMA-021` | `ambre_toile::logic::document::schema::tests::a_rewritten_version_register_closes_no_board_and_splits_none` -- a delta that rewrites the register to 999 while an edit is on its way: the stored copy and the snapshot of the relay open, and every later edit reaches the other peer | none | verified |
| `TOILE-029` | `INV` | A container under a fixed key MUST be created once, with its parent; it MUST NOT be created by the first peer that writes into it. | this spec section 5 | `ambre_toile::logic::convergence_tests::concurrent_notes_edits_converge` -- a frame's `notes`, seeded at frame birth so two concurrent first edits both survive; `ambre_toile::logic::convergence_tests::concurrent_first_decks_converge_on_one_list` -- the deck, where two peers writing a first slide order keep both slides | none | verified |
| `TOILE-030` | `CONC` | The body of a sticky, a text or a shape MUST converge character by character; it MUST NOT be a register two authors race for whole. | this spec section 3; `features/ambre-spec-toile-text-editing.md section 3` | `ambre_toile::logic::convergence_tests::two_authors_typing_in_one_note_both_keep_their_words` -- two peers edit one sticky and one text body apart and both keep their words; `ambre_toile::logic::convergence_tests::two_authors_typing_a_shape_label_both_keep_their_words` -- the same on the label of a rectangle, an ellipse and a triangle; `ambre_toile::logic::convergence_tests::a_pasted_note_and_arrow_keep_their_text` -- a pasted body is a text too, so it merges the same way | none | verified |
| `TOILE-327` | `CONC` | The look of a run and of a paragraph MUST be marks on the letters of the body, one mark key per field. Two peers who type and set looks in one text at once MUST converge, with every letter and every field kept. | this spec section 3; `TOILE-030` | `ambre_toile::logic::state::bodies::tests::two_peers_who_format_align_list_and_type_at_once_read_one_body` -- a run, a letter, an alignment and a list written apart on two boards; `ambre_toile::logic::document::body_marks::tests::a_body_reads_back_with_every_look_it_was_written_with`; `::two_peers_who_format_and_type_at_once_read_one_body`; `ambre_toile::logic::state::bodies::tests::letters_typed_where_bold_ones_went_stay_plain`; `ambre_toile::logic::document::body_marks::tests::two_peers_who_align_one_paragraph_and_list_it_keep_both`; proptest -- `ambre_toile::logic::body_merge::tests::a_change_of_one_side_alone_is_kept_whole`; `::a_letter_typed_anew_keeps_its_look` -- the merge of a close draws the bodies of both sides; `ambre_toile::logic::state::bodies::tests::two_looks_of_one_paragraph_set_at_once_leave_one_of_them`; `ambre_toile::logic::state::bodies::tests::a_paragraph_cut_or_joined_while_a_peer_formats_it_reads_the_same_on_both` -- a split, two joins and a first letter deleted | none | verified |
| `TOILE-386` | `INV` | A table on the board MUST key each cell by the id of its row and the id of its column. | this spec section 3, `grid`; section 5 | `ambre_toile::logic::state::charts::tests::a_cell_keeps_its_row_and_its_column_as_the_table_grows` | none | verified |
| `TOILE-387` | `CONC` | Two peers that each add a column to one table at once MUST both keep their column, with each value they wrote in it. | this spec section 5, `grid` | `ambre_toile::logic::state::charts::tests::two_columns_added_at_once_both_stand`; `ambre_toile::logic::state::charts::tests::properties::two_people_on_one_chart_end_on_one_chart` -- a proptest over every write of a chart | none | verified |
| `TOILE-388` | `CONC` | A value one peer writes in a column another peer deletes at once MUST NOT show in another column. | this spec section 5, `grid` | `ambre_toile::logic::state::charts::tests::a_value_in_a_removed_column_shows_nowhere` | none | verified |
| `TOILE-389` | `INV` | A table on the board MUST hold the order of its rows in one list and that of its columns in another. | this spec section 3, `grid`; section 5 | `ambre_toile::logic::state::charts::tests::an_order_of_the_columns_and_a_new_row_both_stand` | none | verified |
| `TOILE-328` | `INV` | A look MUST sit on letters, so an empty last paragraph MUST read as one with no look. | this spec section 3; `TOILE-327` | `ambre_toile::logic::state::bodies::tests::an_empty_last_paragraph_keeps_no_look` -- the look of the paragraph with letters stays, and the empty one reads plain | none | verified |
| `TOILE-390` | `INV` | A text with no letter MUST keep the list its user picked, on a field of its element. | this spec section 3; `TOILE-328` | `ambre_toile::logic::state::bodies::tests::a_text_with_no_letter_keeps_its_list` -- for a peer, a copy and an undo, and gone once letters came; `ambre_belt::toile::tests::shapes::a_shape_with_no_text_takes_a_list` | none | verified |
| `TOILE-329` | `INV` | A version 3 board MUST open with each body in one look and each style as it was. | this spec section 7; `SCHEMA-010` | `ambre_toile::logic::document::schema::tests::a_version_3_board_opens_with_plain_bodies` -- the body reads whole and plain, and takes a mark; `ambre_toile::message::tests::a_style_of_the_first_layout_reads_whole` -- a register of the older layout reads as the same style, with no alignment and no place | none | verified |
| `TOILE-368` | `INV` | A shape whose tag this build cannot read MUST show as a rectangle, with its box, its style and its label. Each edit of this build MUST leave the stored tag as it was, and each copy MUST carry it. | this spec section 7; `SCHEMA-008` | `ambre_toile::logic::state::codec::tests::a_shape_tag_this_build_cannot_read_outlives_every_edit` -- a foreign tag through a move, a resize, a turn, a restyle, a label, a duplicate, a lock, a delete undone, a paste and a reopening | none | verified |
| `TOILE-369` | `INV` | A version 4 board MUST open with each shape and each body as it was, and with no comment marked as edited. | this spec section 7; `SCHEMA-010` | `ambre_toile::logic::document::schema::tests::a_version_4_board_opens_as_it_was_drawn` -- the elements and the comments read the same before and after the step | none | verified |
* **Budget.** none: a format has no operation to budget. What loading a board costs is the remote
  change row of `ambre-spec-budgets.md section 1`, and leg 4 of `ambre-spec-budgets.md section 4`.
* **Boundary.** none: the containers this table declares reach the relay as ciphertext alone
  (`ZK-001`), and the media entry holds a content hash, never the pixels
  (`features/ambre-spec-toile-media.md section 3`).
* **Verification.** 24 `verified`. What holds is the table's shape: the container
  per subject, and the composite key re-read as its pair. The key set a build writes is held too,
  append-only, by a CI gate, and so is the id width (`TOILE-231`). A note body merges character by
  character (`TOILE-030`). What is loose is the move-invariance two paste tests never walk.

---

## 2. IDENTITY

Each kind has its own `Id<E>` of `ambre_core::id`: `Id<Element>`, `Id<Connector>`, `Id<Frame>` and
`Id<Thread>`. The compiler refuses one kind where another is meant.

* Each id is minted the same way, as `"{peer:016x}_{counter:08x}"` -- 25 characters. `peer` is
  the document `PeerID`; `counter` is a per-session monotonic counter, an `IdCounter`.
* A session mints each counter once, and past `u32::MAX` it mints no id, so an id never repeats
  (`TOILE-269`). What a create answers then is `TOILE-270`, in the engine feature.
* A frame id becomes its element id through `From`. An element id becomes a frame id only through
  the board, `ToileState::frame`, when the element is a frame.
* A comment thread is minted like an element but is never a node of the board. A reaction target
  is an `Id<Element>`.
* A `layers` entry joins a tag and an id with `:`: `"E:{element_id}"` or `"C:{connector_id}"`.
* A `reactions` key joins a target and a user with `/`: `"{target_id}/{user_id}"`. An id is hex and
  `_`, an `Id<User>` is a hyphenated UUID, so neither half can contain the separator. The key of a
  vote ends with `/vote`.
* `crates/ambre-toile/src/message/identity.rs` holds the `NodeId` codec.

Both the id shape and the two composite keys are decisions, with their rejected alternatives in
section 6. The width is `TOILE-231`, the two splits are `TOILE-229`.

---

## 3. CONTAINERS

`State` is `built` when the container exists in `crates/ambre-toile/src/`, `design` when this schema
declares it and no code writes it yet. `LWW` names the unit at which two concurrent writers race:
the last writer takes that whole unit. A nested container carries its path; the leaf is the name the
code uses.

| Container | Loro type | Key | Value | LWW unit | Owning feature document | State |
|---|---|---|---|---|---|---|
| `meta` | Map | `schema_version`, `locale` | `u32`, a BCP 47 tag | the key | -- (foundation; this spec section 7); `1-Foundations/ambre-spec-locale.md` for `locale` | built |
| `board` | Map | `name`, `bg_color`, `grid_size`, `grid_snap` (retired: the scaffold writes it and no reader reads it, `TOILE-UI-467`) | String, `u32`, `f64`, `bool` | the key | viewport | built |
| `elements` | Map | `element_id` | one element map | the element entry | elements | built |
| `elements/{id}` | Map | a field name, per the table below | per field | the field | elements | built |
| `elements/{id}/children` | MovableList | position | `element_id` | list order, no LWW | frames, groups | built |
| `elements/{id}/text` | Text | -- | the body of a note or a text element, or the label of a shape, with its looks as marks | none: char-CRDT | elements | built |
| `elements/{id}/notes` | Text | -- | speaker notes | none: char-CRDT | presentation | built |
| `elements/{id}/grid_rows`, `elements/{id}/grid_cols` | MovableList | position | the id of a row or of a column | list order, no LWW | charts; the table to come | built |
| `elements/{id}/grid_cells` | Map | `"{row_id}/{col_id}"` | `f64` or String | the cell | charts | built |
| `elements/{id}/series` | Map | `"{line_id}/{setting}"` | `f64`, `i64` or String | the key | charts | built |
| `connectors` | Map | `connector_id` | one connector map | the connector entry | connectors | built |
| `connectors/{id}` | Map | a field name, per the table below | per field | the field | connectors | built |
| `connectors/{id}/label` | Text | -- | the edge caption | none: char-CRDT | connectors | built |
| `layers` | MovableList | position | `"E:{element_id}"` or `"C:{connector_id}"` | list order, no LWW | z-order | built |
| `media` | Map | `blake2b` content hash | one media map | the media entry | media | built |
| `media/{hash}` | Map | `w`, `h`, `mime`, `thumb` | `i64`, `i64`, String, Binary | the key | media | built |
| `presentation_order` | MovableList | position | `frame_id` | list order, no LWW | presentation | built |
| `presentation_config` | Map | `transition_ms`, `autoplay`, `loop` | `f64`, `bool`, `bool` | the key | presentation | built |
| `reactions` | Map | `"{target_id}/{user_id}"` | `Binary(postcard(Reaction))` | that user's emoji on that target | reactions | built |
| `reactions` | Map | `"{target_id}/{user_id}/vote"` | `Binary(postcard(Reaction))` | that user's vote on that target | reactions | built |
| `comments` | Map | `thread_id` | one thread map | the thread entry | comments | built |
| `comments/{id}` | Map | `anchor`, `resolved`, `messages` | `Binary(postcard(CommentAnchor))`, `bool`, the list below | the key | comments | built |
| `comments/{id}/messages` | MovableList | position | one message map | list order, no LWW | comments | built |
| `comments/{id}/messages/{n}` | Map | `author`, `ts`, `edited`, `body` | String, `i64`, `i64` or absent, the text below | the key | comments | built |
| `comments/{id}/messages/{n}/body` | Text | -- | the message body | none: char-CRDT | comments | built |
| `tags` | Map | `tag_id` | `{label, color}` | the tag entry | elements | design |
| `timer` | Map | `ends_at`, `running` | `i64`, `bool` | the key | reactions | design |
| `vote_session` | Map | `open`, `cap` | `bool`, `u8` | the key | reactions | design |

**The element map, field by field.** `Kinds` names the element types that carry the field. A frame is
an ordinary element and carries the whole geometry block. A **group carries no coordinates at all**,
because its box is the derived union of its members (`TOILE-009`,
`features/ambre-spec-toile-groups.md`). A reader of a group's map finds the type, the rotation, the
lock and the style, and reads the box from the derived cache.

| Field | Type | Holds | Kinds | State |
|---|---|---|---|---|
| `type` | String | `sticky`, `shape`, `text`, `image`, `frame`, `group`, `drawing`, `embed`, `doc_embed`, `chart` | every | built |
| `x`, `y`, `w`, `h` | `f64` | the world AABB, top-left, pre-rotation | every but `group` | built |
| `rot` | `f64` | radians, about the AABB centre | every | built |
| `locked` | `bool` | the advisory lock | every | built |
| `fill` to `place` | per field | the style, one key per field, per the table of the style below (`TOILE-018`) | every | built |
| `style` | Binary | the layout version byte then `postcard(ElementStyle)`: the whole style of a board older than version 5. This build reads it and writes none (`TOILE-UI-071`) | every | built |
| `link` | Binary | `postcard(LinkTarget)`; absent means no link | every | built |
| `name` | String | the frame title, which Find reads | `frame` | design |
| `text` | Text | the body, seeded at birth (`TOILE-030`, `TOILE-029`); for a shape, its label (`TOILE-309`) | `sticky`, `text`, and a `shape` of any tag but `line` and `path` | built |
| `list` | `i64` | the list of a body with no letter, in the code of its mark (`TOILE-390`) | those of `text` | built |
| `shape` | String | `rect`, `ellipse`, `triangle`, `diamond`, `parallelogram`, `cylinder`, `hexagon`, `line`, `path`; another tag shows as a rectangle (`TOILE-368`) | `shape` | built |
| `path` | String | the SVG path data of a vector node | `shape` | built |
| `points` | Binary | `postcard(Vec<StrokePoint>)`, the raw samples | `drawing` | built |
| `hash` | String | a key into `media` | `image` | built |
| `url` | String | the sandboxed web address | `embed` | built |
| `doc_id`, `doc_type` | String | the nested document reference | `doc_embed` | built |
| `layout_direction` to `layout_sizing` | per field | the layout rule, one key per field, per its table below (`TOILE-FEAT-009`) | `frame` | built |
| `chart_kind` and the other settings of a chart | per field | one key per setting (`1-Foundations/ambre-spec-charts.md section 3`) | `chart` | built |
| `series_in` | String | `rows` when the rows of the table are the series; absent, the columns are | `chart` | built |
| `description` | String | the text a screen reader hears | `chart` | built |
| `solid` | Binary | `postcard(Solid)`: the 3D settings of an imported chart | `chart` | built |
| `title`, `tags`, `assignee`, `due` | -- | the deferred card fields | `card` | design |

**The marks of a body.** Each field of a look is a mark key of its own on `text`, so two fields set at
once never race (`TOILE-327`). An absent mark reads as the style of the element. A value that no build
writes sets nothing.

| Mark | Type | Holds | At its end |
|---|---|---|---|
| `b`, `i`, `u`, `s` | `bool` | the weight, the slant, the underline, the strikethrough | a letter typed after it joins |
| `fg` | `i64` | the ink, as `0xRRGGBBAA` | the same |
| `fs` | `f64` | the size, in points | the same |
| `ff` | String | the family | the same |
| `al` | `i64` | the alignment of the paragraph | a letter typed before it joins |
| `li` | `i64` | nine times the kind of the list, plus the level | the same |

A paragraph mark covers the letters of its paragraph and the break that closes it. The last paragraph
has no break, so with no letter it holds no mark (`TOILE-328`).

**The style, field by field.** An absent key reads as the default look (`TOILE-372`).

| Key | Type | Holds |
|---|---|---|
| `fill`, `stroke`, `ink` | `i64` | the fill, the border and the text colour, as `0xRRGGBBAA`; -1 is no colour |
| `stroke_w`, `corner` | `f64` | the width of the border and the corner radius, in board units |
| `opacity` | `f64` | from 0 to 1 |
| `family` | String | the family of the text; an empty label names none |
| `size` | `f64` | the size of the text, in points; 0 is automatic |
| `weight` | `i64` | the weight of the text |
| `italic`, `underline`, `strike` | `bool` | the slant, the underline, the strikethrough |
| `shadow` | Binary | `postcard(Option<Shadow>)`: the colour, the offset and the blur are one field |
| `align` | `i64` | the alignment, 0 to 3; -1 follows the kind |
| `place` | `i64` | the place in the height: 0 top, 1 middle, 2 bottom; -1 follows the kind |

**The default look**, frozen for version 6:

| Kind | Look |
|---|---|
| each kind, but for the rows below | white, a border of `#333333` 1 unit wide, square corners, an opacity of 1, a text of 12 points |
| a note | the fill `#fef08a`, no border, an automatic size |
| a rectangle | corners of 10 units, an automatic size |
| any other shape with an area | an automatic size |
| an arrow | no border colour |
| a chart | no fill and no border |
| a shape of a later build | the look of an ellipse; what it draws otherwise is written at its birth |
| a kind of a later build | the look of the first row, on the same terms |

**The base.** On an older board, the `style` register takes the place of the default look, and the keys
lie over it (`TOILE-UI-071`).

**The layout rule, field by field.** No direction means free positioning, whatever the other keys hold.
Another absent key reads as its default, frozen for version 5.

| Key | Type | Holds | Default |
|---|---|---|---|
| `layout_direction` | `i64` | 0 a row, 1 a column, 2 rows that wrap | no rule |
| `layout_gap` | `f64` | the space between two members, in board units | 0 |
| `layout_padding` | Binary | `postcard(Padding)`: the top, the right, the bottom and the left | 0 on each side |
| `layout_align` | `i64` | along the direction: 0 near, 1 centred, 2 far, 3 spread | 0 |
| `layout_cross` | `i64` | across it: 0 near, 1 centred, 2 far | 0 |
| `layout_sizing` | `i64` | 0 fixed, 1 hug, 2 fill | 0 |

**The connector map, field by field.**

| Field | Type | Holds | State |
|---|---|---|---|
| `from`, `to` | String | the endpoint `element_id`s | built |
| `from_anch`, `to_anch` | String | `t`, `b`, `l`, `r`, `c`, or `f:{u}:{v}` for a free anchor | built |
| `path_type` | String | `s` straight, `e` elbow, `c` curved | built |
| `arrow_start`, `arrow_end` | `bool` | the two end caps | built |
| `label` | Text | the edge caption, seeded empty at birth | built |
| `fill` to `place` | per field | the style, as for an element (`TOILE-018`) | built |
| `style` | Binary | the whole style of a board older than version 5, as for an element | built |

**Absence is a value** (`TOILE-230`). No `link` key means no hyperlink; no `layout_direction` key means
free positioning. An empty `presentation_order` list means no deck; no `reactions` key under a target
prefix means no reaction. No container carries a "cleared" marker.

---

## 4. HIERARCHY

* `LoroDoc` root
  * `meta`
  * `board`
  * `elements`
    * per element, keyed by `element_id`: the geometry and payload fields
      * for a frame or a group: `children`, `notes` and the layout keys
      * for a chart: `grid_rows`, `grid_cols`, `grid_cells` and `series`
  * `connectors`
    * per connector, keyed by `connector_id`: the endpoints, the anchors, the path kind, the end
      caps, and `label`
  * `layers`
  * `media`
    * per blob, keyed by content hash: `w`, `h`, `mime`, `thumb`
  * `presentation_order`
  * `presentation_config`
  * `reactions`
  * `comments`
    * per thread, keyed by `thread_id`: `anchor`, `resolved`, `messages`
      * per message: `author`, `ts`, `body`
  * `tags`, `timer`, `vote_session`

---

## 5. CONTAINER NOTES

Only where a schema decision needs a reason. 40 words each.

* **`board`.** `name` is declared and unwritten: `from_doc` seeds the three display keys and no
  command sets a board name. No rule says what a peer reads when the key is absent.
* **`elements`.** One flat map holds every kind, frames and groups included. A parallel `frames`
  map would need its own move, resize, delete and reorder commands, and would split paint order
  over two structures.
* **`elements/{id}/notes`.** Seeded empty at frame birth, not on the first edit. A container
  broadcast in the creation delta lets two concurrent first edits target the same text. A lazy seed
  mints rival containers and drops one side.
* **`elements/{id}` payload.** The fields sit flat in the element map. The `payload` sub-map of the
  earlier design is not built, and one map fewer merges per element.
* **`grid_rows`, `grid_cols`, `grid_cells`.** The values of a chart, seeded with the element so that no
  edit mints a rival list. A column is one new id, never a move of the cells after it: two people who
  add one at once get two.
* **A line of the grid that goes.** Its id leaves the list, its cells stay unread, and undo puts the
  same id back. A list may hold one id twice after an undo, and the reader keeps the first.
* **`elements/{id}/series`.** Flat keys, seeded empty with the chart. The settings of a series stand under
  the id of its line, so they follow it when the order changes. `slot` is the colour the theme gives it.
* **The table to come** takes the same two lists, with a text per cell. Two peers may then open one
  empty cell at the same moment. That case is its own to settle, in version 7.
* **`connectors`.** Endpoints and a path kind, never geometry. Routing is recomputed on read, so
  moving an element writes one register and no connector op (`TOILE-006`).
* **`layers`.** One list for elements and connectors, so a connector can sit behind an element. A
  tagged string keeps the list flat and order-preserving.
* **`media`.** The entry holds the dimensions, the type and an inline thumbnail, never the pixels.
  The full blob is content-addressed and encrypted (`features/ambre-spec-toile-media.md section 3`).
* **`presentation_order`, `presentation_config`.** Two root containers rather than one map holding
  them. A root container's identity is its name. Every peer addresses the same one, and none is
  created by the first peer to build a deck (`TOILE-029`).
* **`reactions`.** A flat composite key, not a sub-map per target. A per-target sub-map is created
  on the first reaction to that target. Two peers reacting at once mint rival containers, and one
  set of reactions is dropped.
* **`comments`.** Each thread is its own entry under a deterministic root, so two peers commenting
  on one spot mint distinct threads. Message order is the list order; `ts` is display only, because
  a clock is untrusted.
* **`tags`, `timer`, `vote_session`.** Declared and unwritten. The tag palette rides with the
  deferred `card`; the timer and the vote session are the facilitation layer, out of the MVP.

---

## 6. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A minted `Id<Element>` carried as the map key, and as the value of every reference to it | a positional or slot-derived key | every reorder invalidates it, and a reorder is the whole gesture the board exists for. A minted id is invariant under a move, a reorder, a regroup and a delete, so a connector endpoint, a frame child list, a `layers` entry and a reaction key all keep resolving |
| A minted `Id<Element>` carried as the map key, and as the value of every reference to it | the Loro slot id (`ListItemId`) | `LoroMovableList::mov` reassigns the moved element's op id, so every reference keyed by that slot is orphaned on the first reorder. It is the same call Trame reversed for its rows (`ambre-spec-trame-schema.md section 6`) |
| `{peer:016x}_{counter:08x}`, fixed width | a document-global monotonic counter | it costs one LWW collision per concurrent create, on a board where concurrent create is the normal case. Two peers minting at the same moment draw a distinct `peer`, so identity needs no coordination and both creations survive |
| One register per field of a style | one binary register for the whole style | it loses a change: Alice colours a shape while Bob thickens its border, and one of the two is dropped. The mixture the whole register prevents is what the two users asked for. The owner ruled it on 2026-12-26. Trame keeps the whole register for a cell (`SCHEMA-001`) |
| A field at the default look has no key | each key seeded at birth | fifteen keys per element, for a look most elements never leave |
| An older `style` register stays as the base | a step that rewrites it into keys | the writes of a step never travel, and the step deletes the register. A restyle made offline at version 4 then reaches a peer that no longer reads it, and the two boards differ for good |
| A cell of a grid keyed by the ids of its lines | the position of the cell, as `R2C3` | a column added on the left moves every key after it. Two peers who each add one then write the cells of the other |
| A cell of a grid keyed by the ids of its lines | one binary register for the whole table | two peers who fill two cells at once would lose one of them |
| `locked` and `link` outside `ElementStyle` | folding both into `ElementStyle` | it puts three unrelated concerns on one register, and a restyle then silently reverts a lock. A lock is a lifecycle flag and a link is navigation; neither is a visual attribute |
| A frame is an ordinary element | a parallel `frames` map | it duplicates the move, resize, delete and reorder surface, and splits paint order over two structures. As an element there is one lifecycle for every node and one `layers` list, and frame-specific content is three payload fields |
| A group is a frame without chrome | an independent `groups` container with its own membership list | it is a third lifecycle, and two membership rules to keep in step. Reusing the frame's machinery costs one element type and no new container, and the group's bounds are the derived union of its members |
| `layers` holds a tagged string, not a sub-map | a `LoroMap` per entry | it is a container per z-order slot, and a reorder that touches two structures. A tagged string keeps the list flat and order-preserving, and a `mov` is one operation on one element |
| The deck in two root containers | one `presentation` map holding an `order` list and a `config` map | a sub-container under a fixed key is created by the first peer that writes into it, so two peers building a deck at the same moment mint rival lists and the engine keeps one. A root container is addressed by its name, which every peer computes alike |
| A flat `"{target_id}/{user_id}"` key for a reaction | a nested sub-map per target | it is created lazily by the first reactor, so two peers reacting on a fresh target mint rival containers and Loro drops one. The `reactions` root always exists, so concurrent inserts under distinct composite keys all converge, and splitting on the first `/` recovers the target |
| Keyed by `Id<User>`, never `PeerID` | keying by `PeerID` | it counts one vote twice and leaves a vote no later session can remove. `PeerID` is per session, so one user on two devices votes twice, while a reaction must survive a reload, a key rotation and a second device |
| Raw stroke samples only, never the smoothed curve | storing the smoothed polyline beside the samples | smoothing is a pure function of the samples, so replicating it costs bandwidth and can disagree with a peer's own render |
| A nested Ambre document is a reference, never inlined | inlining the child's content into this board | it is one key for two documents, and a viewer of the board reads a document they were never granted. As a reference the child keeps its own `Id<Document>`, `DocumentKey` and `LoroDoc`, the relay sees no embedding table, and the child's access rules stay the child's |
| No `styles` dictionary | a shared style dictionary with an `s` indirection | it is a lookup paid before its benchmark. A board holds far fewer distinct styles than a spreadsheet holds cells, and the deduplication is unmeasured |

---

## 7. FORMAT DUTIES

| Duty | Rule | Where |
|---|---|---|
| Version | root `meta`, key `schema_version` (`u32`); absent means 0 | architecture section 2.D; `TOILE-027` |
| Read | equal proceeds, older migrates, newer is refused whole (`SchemaError::DocumentTooNew`), read in a scratch document so a refusal writes nothing | architecture section 2.D; `ambre-spec-schema-version.md section 2` |
| Migration | the registry lives in `ambre-toile` (`logic/document/schema.rs`), one row per bump; the foundation owns the protocol, never the semantics. Version 1 is the first layout. The row from 1 to 2 adds `meta.locale`, the board's language: an absent key reads as no locale, so the step stamps the register and rewrites nothing. `shapes_and_frame@v1-s1` is frozen in the commit that bumps. The row from 2 to 3 seeds an empty `text` on each rectangle, ellipse and triangle, in key order, so a label exists before anyone types (`TOILE-309`, `TOILE-029`); it writes no words. `shapes_and_frame@v1-s2` is frozen in the commit that bumps. The row from 3 to 4 stamps the register and rewrites nothing: a body with no mark is one run in the style of its element, and a style of the older layout reads with no alignment and no place (`TOILE-329`). A client at version 3 refuses the board whole. `shapes_and_frame@v1-s3` is frozen in the commit that bumps. The row from 4 to 5 stamps the register and rewrites nothing: it gives each field of a style a key of its own, over the `style` register an older board holds (`TOILE-018`, `TOILE-UI-071`). It gives each field of a layout rule a key too, and reads no `autolayout` register: no build let a user write one. It adds the tags `diamond`, `parallelogram`, `cylinder` and `hexagon`, and the `edited` time of a comment message, absent when never corrected (`TOILE-369`, `TOILE-FEAT-126`). `shapes_and_frame@v1-s4` is frozen in the commit that bumps. The row from 5 to 6 stamps the register and rewrites nothing: it adds the kind `chart`, whose table holds its own values (`TOILE-386`). `shapes_and_frame@v1-s5` is frozen in the commit that bumps | architecture section 2.D; `SCHEMA-010` |
| Bump | a key, a value type or the meaning of a value changes: `SCHEMA_VERSION` rises and one named fixture is frozen in the same commit | `SCHEMA-018`; `ambre-spec-schema-version.md` `SCHEMA-017`; `ambre-spec-fixtures.md section 2` |
| Unknown field | a field of a style whose value this build cannot read shows as the default look, and the other fields stay. `postcard` decodes a blob whole, so a `style` register of an unknown layout falls back whole. Each raises one warning per import (`SCHEMA-003`) | architecture section 2.D |
| Size, ids | an id is 25 bytes and a `layers` entry 27; a 50 000-element board is 1.3 MB of ids alone | this spec section 2; `TOILE-231` |
| Size, blobs | `media` carries a thumbnail inline and the full blob out of band; the board never holds pixels | `features/ambre-spec-toile-media.md section 3` |
| Deltas | a remote delta carries no version and applies blind; mixed-version live editing is bounded, not solved. A client at version 4 beside one at version 5 reads no style key, so it shows the element in its older style, or in a plain one. It shows a diamond as a rectangle, and its edits keep the tag (`TOILE-368`). A boolean operation there cuts the rectangle, and an export there writes it. A client at version 5 beside one at version 6 shows a chart as a rectangle | architecture section 2.D |

---

## 8. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| That nothing derived enters the document: a routed connector, a smoothed stroke, a group's bounds | the connectors, freehand and groups features; `TOILE-006`, `TOILE-008`, `TOILE-009`. Toile has three derived quantities and one row each, where Trame has one and holds it here (`TRAME-010`) |
| What a locked element refuses, and how far the lock binds | the elements feature; `TOILE-012` |
| When a connector goes dangling, and what the user is offered | the connectors feature; `TOILE-007` |
| Where a comment pin anchors, and what a deleted anchor renders | the comments feature; `TOILE-024`, `TOILE-025` |
| That a child paints after its frame | the frames feature; `TOILE-011` |
| That one command is one undo item | the engine; `TOILE-014` |
| How a hash becomes pixels | `features/ambre-spec-toile-media.md section 3` |
| Who may write, and what the server enforces | architecture section 2.D; `ambre-spec-server.md` |
| That a document newer than the binary is refused whole | `ambre-spec-schema-version.md`; `SCHEMA-008` |
