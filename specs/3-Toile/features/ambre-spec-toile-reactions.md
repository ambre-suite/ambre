# AMBRE -- FEATURE: REACTIONS AND VOTES

**Type:** Vertical (feature)

> A user drops an emoji on a note and everyone sees it, with a count. A workshop reads the board at a
> glance: what the group liked, what it agreed on.

One user has one emoji and one vote per element. Another emoji replaces the first, so a count is a
count of people. The same press again takes it back.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The menu machinery that carries the picker
is `features/ambre-spec-toile-menus.md` and is not restated here.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-007` | `CONC` | A reaction MUST be keyed by the person, not the session: the same user reacting from two devices MUST count once. | this spec section 3; section 5 | `ambre_toile::logic::convergence_tests::same_user_two_devices_is_one_entry` -- it reacts from two states carrying one identity, syncs both ways and reads a single voter on each | none | verified |
| `TOILE-FEAT-116` | `INV` | A reaction MUST count only when its last write resolves to the user its key names. | this spec section 3; `AUTHOR-039` | `ambre_toile::logic::state::comments::tests::a_reaction_under_the_key_of_another_member_counts_for_no_one` -- an entry Mallory writes under Alice's key counts for no one, and reads as no reaction of Alice | none | verified |
| `TOILE-FEAT-055` | `CONC` | Two users reacting at once on the same target MUST both keep their reaction, however fresh the target is. | this spec section 3; section 5 | `ambre_toile::logic::convergence_tests::concurrent_reactions_distinct_users_converge` -- it syncs two identities both ways and reads one chip counting two on each | none | verified |
| `TOILE-FEAT-019` | `INV` | A count MUST be derived on read rather than stored. | this spec section 3; section 5 | structural -- no container holds a count (`ambre-spec-toile-schema.md section 3`) and both derivations fold the entry set on every read | none | verified |
| `TOILE-FEAT-010` | `OBS` | A deleted target MUST NOT carry a badge on the board, rather than surface a dangling one. | this spec section 3; section 5 | `ambre_toile::logic::convergence_tests::derive_viewport_carries_counts_and_skips_deleted_target` -- it deletes a reacted target and reads a derived map that no longer holds it | none | verified |
| `TOILE-FEAT-056` | `OBS` | Asking one deleted target for its count MUST answer nothing, on the same terms. | this spec section 3 | `ambre_toile::logic::convergence_tests::counting_skips_a_deleted_target` -- it asks the single-target path after the delete. That path is a second guard, on the element map rather than on the visible set, and the only caller it has is that test (section 6) | none | verified |
| `TOILE-FEAT-057` | `OBS` | The board's counts MUST cover what is on screen, so a reacted target scrolled out of view costs nothing to derive. | this spec section 3; `ambre-spec-budgets.md section 1` | `ambre_toile::logic::convergence_tests::a_reacted_target_out_of_view_is_left_out_of_the_frame` -- the frame leaves the target out, and the board still counts it | none | verified |
| `TOILE-FEAT-058` | `INV` | The chips of one target MUST keep the order of their first reaction, so a count does not shuffle under the reader. | this spec section 3; `research/ambre-toile-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | not built | unbuilt -- lands with the `Toile takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TOILE-FEAT-059` | `OBS` | Votes on a target MUST fold into one signed total and one voter count. | this spec section 3; section 4, the vote chip | `ambre_toile::logic::convergence_tests::same_user_two_devices_is_one_entry` -- it reads the voter count for a single positive weight; `ambre_toile::logic::convergence_tests::votes_fold_into_one_signed_total_and_one_count` -- weights of opposite signs, and a zero total that still counts its voters | none | verified |
| `TOILE-UI-080` | `OBS` | A badge MUST keep one screen size through the whole zoom range. | this spec section 4; `research/ambre-toile-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | `ambre_toile::ui::reactions::tests::a_badge_keeps_one_screen_size_through_the_zoom` -- the same pills at 1x and 4x | none | verified |
| `TOILE-UI-299` | `OBS` | A badge row MUST stay legible over whatever it sits on, in edit mode and in presentation alike. | this spec section 4; `research/ambre-toile-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | `ambre_toile::ui::view::driver::view_tests::the_overlays_stack_peers_then_badges_then_pins` -- the row paints in the overlay, above the board and the peers; `ambre_toile::ui::view::driver::view_tests::a_presentation_keeps_the_badges` | none | verified |
| `TOILE-FEAT-022` | `CONC` | A member MUST have at most one vote on a note, and the votes of two members MUST both count. | this spec section 3, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::opposites::a_member_votes_for_a_note_and_takes_the_vote_back` -- a press, the vote of a second member, then a second press; `ambre_belt::toile::tests::marks::a_vote_stands_when_the_board_opens_again` | none | verified |
| `TOILE-FEAT-100` | `CONC` | A vote MUST leave the voter's emoji on that target, cast at the same moment on two devices or not. | this spec section 3; section 5, ruled by the owner on 2026-12-26 | `ambre_toile::logic::convergence_tests::a_vote_and_an_emoji_cast_at_once_both_stand` -- one device votes while the other reacts, and a second member votes too: one emoji and two votes stand on the three boards | none | verified |
| `TOILE-FEAT-024` | `CONC` | A shared timer MUST show every participant the same remaining time. | this spec section 3 | not built | unbuilt -- lands with the `The facilitation layer` Story (`ambre-roadmap.md` V1) | unimplemented |
| `TOILE-FEAT-106` | `CONC` | A participant joining a running timer MUST see it running. | this spec section 3 | not built | unbuilt -- lands with the `The facilitation layer` Story (`ambre-roadmap.md` V1) | unimplemented |
| `TOILE-FEAT-025` | `INV` | A vote session MUST cap each user's votes. | this spec section 3; `features/ambre-spec-toile-elements.md section 3` | not built | unbuilt -- lands with the `The facilitation layer` Story (`ambre-roadmap.md` V1) | unimplemented |
| `TOILE-FEAT-101` | `INV` | The cap on a vote session MUST be advisory: it MUST NOT be enforced against a peer. | this spec section 3; `features/ambre-spec-toile-elements.md section 3` | not built | unbuilt -- lands with the `The facilitation layer` Story (`ambre-roadmap.md` V1) | unimplemented |

### 1.2 React to an element

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-060` | `PRE` | The caller MUST name a target the board still holds. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_reaction_on_a_missing_target_answers_an_error` -- reacting on a ghost target reads a `NoSuchElement` error back and writes nothing | none | verified |
| `TOILE-FEAT-061` | `POST` | Another emoji MUST replace the user's own emoji, so a count stays a count of people. | this spec section 3 | `ambre_toile::logic::convergence_tests::react_add_change_remove_updates_counts` -- a heart takes the place of a thumb and counts one | none | verified |
| `TOILE-FEAT-062` | `POST` | A reaction that changes something MUST reach the other users. | this spec section 3 | `ambre_toile::logic::convergence_tests::react_broadcasts_delta_and_leaves_no_undo_item` -- it reads an outcome carrying an update | none | verified |
| `TOILE-FEAT-067` | `POST` | A reaction that changes something MUST repaint the badges of that target, on this screen too. | this spec section 4 | `ambre_toile::logic::convergence_tests::react_broadcasts_delta_and_leaves_no_undo_item` -- it reads an outcome announcing that target, and the view queues a fresh board for an announced target; `ambre_app::shell::toile_entries::a_reaction_lands_on_the_selection_and_comes_off` -- through the page of a board | none | verified |
| `TOILE-FEAT-020` | `POST` | A press over no element MUST do nothing at all: no delta, and nothing to undo. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_reaction_on_no_element_does_nothing` | none | verified |
| `TOILE-FEAT-063` | `POST` | An element that holds the emoji already MUST take no write, while another element of the selection lacks it. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_press_over_several_elements_places_first_and_takes_back_next` -- the outcome names the second element alone | none | verified |
| `TOILE-FEAT-133` | `POST` | An emoji or a vote the user has on every selected element, pressed again, MUST come off all of them. | this spec section 3; section 5, ruled by the owner on 2026-12-26 | `ambre_toile::logic::convergence_tests::a_press_over_several_elements_places_first_and_takes_back_next`; `ambre_toile::ui::view::driver::view_tests::opposites::an_act_on_a_selection_comes_off_after_the_board_is_opened_again` -- the user runs the heart entry twice, the second time in a later session | none | verified |
| `TOILE-FEAT-021` | `FAIL` | A reaction MUST NOT be written before the user's canonical identity is known. | this spec section 3 | `ambre_toile::logic::convergence_tests::react_before_session_ready_is_a_noop` -- it reacts on a state with no identity and reads nothing broadcast and no count | none | verified |
| `TOILE-FEAT-064` | `FAIL` | A reaction the client cannot write MUST tell the user, rather than leave the gesture looking applied. | this spec section 3; section 6 | `ambre_toile::logic::state::reactions::tests::a_reaction_that_will_not_encode_answers_a_write_failure` -- it encodes a value that refuses to be written and requires a typed write failure back, so the warning-and-empty-outcome the code used to answer fails it; `ambre_toile::logic::state::reactions::tests::a_reaction_encodes` -- the other side: the reaction the board stores encodes, so only the failing arm answers an error | none | verified |
| `TOILE-FEAT-065` | `FRAME` | Reacting MUST NOT touch anybody else's reaction on that target. | this spec section 3; section 5 | structural -- the write is one insert or one delete under the key built from this user's identity, so no other user's key is reachable | none | verified |

### 1.3 Withdraw a reaction

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-FEAT-023` | `POST` | An undo MUST NOT retract a reaction: a reaction MUST leave no undo item, as a comment leaves none. | this spec section 3, why a reaction leaves no undo item; `TOILE-014` | `ambre_toile::logic::convergence_tests::react_broadcasts_delta_and_leaves_no_undo_item` -- the undo after a reaction takes back the sticky before it, and the redo brings the sticky back with its reaction; `ambre_toile::ui::view::view_tests::each_command_keeps_the_rules_of_its_home` -- an undo after each reaction entry of the menu leaves the reactions as they stand | none | verified |
| `TOILE-FEAT-066` | `FRAME` | Taking back a vote or an emoji MUST NOT touch any other entry on that target. | this spec section 3 | `ambre_toile::logic::convergence_tests::react_add_change_remove_updates_counts` -- the vote comes off and the heart of the same user stays; `ambre_toile::logic::convergence_tests::a_vote_and_an_emoji_cast_at_once_both_stand` -- one member takes back their vote, and the vote of the other stays | none | verified |

### 1.4 Pick an emoji

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-081` | `POST` | One reaction gesture MUST apply to every element of the selection. | this spec section 4 | `ambre_toile::ui::menu::tests::react_emoji_resolves_to_one_command_for_the_selection` -- it resolves one entry against two selected elements and reads one command for both, carrying the picker's glyph; `ambre_toile::ui::view::driver::view_tests::opposites::one_reaction_reaches_every_pressed_element` -- it presses two shapes, runs the entry and reads a badge on each; `ambre_app::shell::toile_entries::a_reaction_lands_on_the_selection_and_comes_off` -- through the page of a board | none | verified |
| `TOILE-UI-300` | `POST` | The entry of an emoji the user has on the selection MUST take back this user's own emoji, and only their own. | this spec section 4 | `ambre_toile::ui::view::driver::view_tests::opposites::an_act_on_a_selection_comes_off_after_the_board_is_opened_again` -- the per-user half is held by `TOILE-FEAT-065`; `ambre_app::shell::toile_entries::a_reaction_lands_on_the_selection_and_comes_off` -- through the page of a board | none | verified |
| `TOILE-UI-301` | `FRAME` | The picker MUST NOT place an emoji it does not show: it has four entries. | this spec section 4; section 5 | structural -- the arm matches the four fixed command ids and looks their glyph up in the same table the menu renders from | none | verified |
| `TOILE-UI-563` | `POST` | A selection of elements MUST offer the four emoji in its bar, its menu, its panel and the quick sheet of a phone. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::panel::tests::the_kind_of_the_selection_orders_the_sections`; `ambre_toile::ui::panel::tests::the_bar_reads_the_entries_of_the_mockup`; `ambre_toile::ui::view::driver::view_tests::opposites::one_reaction_reaches_every_pressed_element`; `ambre_toile::tests::chrome_marks::the_bar_opens_the_emoji_and_the_link`; `ambre_toile::tests::chrome_marks::the_menu_edits_the_link_and_lists_the_emoji_in_one_row` -- the keys reach each emoji of the row; `ambre_toile::tests::chrome_marks::the_panel_shows_the_link_and_the_emoji`; `ambre_toile::tests::chrome_marks::the_quick_sheet_shows_the_emoji_above_its_entries` -- none over an arrow; `ambre_belt::toile::tests::marks::the_bar_links_and_reacts_and_the_board_keeps_both` | none | verified |
| `TOILE-UI-571` | `POST` | An emoji entry MUST read pressed exactly when the user has that emoji on each element of the selection. | this spec section 4, ruled by the owner on 2026-12-26 | `ambre_toile::ui::marks::tests::an_entry_reads_pressed_when_the_selection_holds_it`; `ambre_toile::ui::view::driver::view_tests::opposites::a_reaction_reads_pressed_when_every_pressed_element_holds_it` -- it presses two shapes, reacts on one, then on both; `ambre_toile::tests::chrome_marks::the_bar_opens_the_emoji_and_the_link`; `ambre_toile::tests::chrome_marks::the_menu_edits_the_link_and_lists_the_emoji_in_one_row`; `ambre_toile::tests::chrome_marks::the_panel_shows_the_link_and_the_emoji`; `ambre_toile::tests::chrome_marks::the_quick_sheet_shows_the_emoji_above_its_entries`; `ambre_belt::toile::tests::marks::the_bar_links_and_reacts_and_the_board_keeps_both` | none | verified |
| `TOILE-UI-581` | `POST` | The vote MUST be offered over one selected note, and over no other selection. | this spec section 4, ruled by the owner on 2026-12-26; `CHROME-696` | `ambre_toile::ui::view::driver::view_tests::opposites::a_member_votes_for_a_note_and_takes_the_vote_back` -- the menu; `ambre_toile::ui::view::driver::view_tests::opposites::a_vote_is_for_one_note_alone` -- a shape, two notes, and the palette; `ambre_toile::ui::panel::tests::the_bar_reads_the_entries_of_the_mockup`; `ambre_toile::tests::chrome_marks::a_note_offers_the_vote_on_each_surface` -- the bar, the panel and the quick sheet, each pressed when the user voted; `ambre_belt::toile::tests::marks::a_vote_stands_when_the_board_opens_again` | none | verified |

### 1.5 Paint the badge row

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-079` | `POST` | Every visible target carrying a count MUST paint a badge row. | this spec section 4 | `ambre_toile::ui::reactions::tests::chip_row_paints_only_counted_elements` -- it paints a counted element and reads a filled chip pill | none | verified |
| `TOILE-UI-302` | `POST` | A visible target with no count MUST paint nothing, so an untouched element stays untouched. | this spec section 4 | `ambre_toile::ui::reactions::tests::chip_row_paints_only_counted_elements` -- exactly one pill, under the counted element; `ambre_toile::ui::reactions::tests::empty_reactions_paint_nothing` | none | verified |
| `TOILE-UI-303` | `POST` | A board nobody has reacted to MUST cost no drawing at all. | this spec section 4 | `ambre_toile::ui::reactions::tests::empty_reactions_paint_nothing` -- it reads a pass that records no operation whatsoever | none | verified |
| `TOILE-UI-304` | `POST` | Votes on a target MUST collapse into one trailing chip that shows how many members voted. | this spec section 4, the vote chip, ruled by the owner on 2026-12-26 | `ambre_toile::ui::reactions::tests::votes_collapse_into_one_trailing_chip` -- one chip after the emoji chips, on the accent when the vote of the user is in it | none | verified |
| `TOILE-UI-305` | `FRAME` | Painting badges MUST NOT change the board. | this spec section 4 | type-level -- the pass takes the derived board by shared reference and a drawing surface, so it has nothing to write to | none | verified |

* **Budget.** the whole-viewport count in one scan of the reactions map, the reaction-count row of
  `ambre-spec-budgets.md section 1`. The derivation is one pass over the reactions, not one
  pass per element. It costs what the board has reacted to and not what it holds.
* **Boundary.** none of its own: a reaction is written to the document, and `ZK-001` seals every
  payload before it leaves the client. The emoji is document data like any other.
* **Verification.** 35 `verified`, 5 `unimplemented`. What holds is the convergence: two devices,
  two users, a deleted target and a target out of view. Both refusals answer an error a test reads.
  The painting holds too: the chip count, its size through the zoom, the emoji order, the vote chip
  and the row's place above the peers. What stays open is the vote surface and the facilitation
  layer, which no Story has built.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| reacts with a heart on a note | reacts with a heart on the same note | two entries, one per user | one heart chip, counting two (`TOILE-FEAT-055`) | `logic::convergence_tests::concurrent_reactions_distinct_users_converge` |
| reacts from her laptop | -- | one entry | one heart, counting one, however many devices Alice opens (`TOILE-FEAT-007`) | `logic::convergence_tests::same_user_two_devices_is_one_entry` |
| replaces her heart with a check | watches | Alice's one entry, now a check | the heart gone and the check counting one (`TOILE-FEAT-061`) | `logic::convergence_tests::react_add_change_remove_updates_counts` |
| reacts on a note | deletes that note | the note gone, the entry kept | no badge, and no arrow to nowhere (`TOILE-FEAT-010`) | `logic::convergence_tests::derive_viewport_carries_counts_and_skips_deleted_target` |
| scrolls the note off screen | -- | the entry kept | the same nothing: the board's counts are culled with the board (`TOILE-FEAT-057`) | `ambre_toile::logic::convergence_tests::a_reacted_target_out_of_view_is_left_out_of_the_frame` |
| presses her heart again | watches | no entry of Alice | the heart gone (`TOILE-FEAT-133`) | `logic::convergence_tests::react_broadcasts_delta_and_leaves_no_undo_item` |
| votes from her laptop, and reacts from her tablet at the same moment | votes too | three entries: her emoji, her vote, Bob's vote | one emoji and a total of two (`TOILE-FEAT-100`) | `logic::convergence_tests::a_vote_and_an_emoji_cast_at_once_both_stand` |

---

## 3. MODEL

**Containers.** The `reactions` map holds the emoji of a user on a target under the composite key
`"{target_id}/{user_id}"`. Their vote has a key of its own, `"{target_id}/{user_id}/vote"`
(`ambre-spec-toile-schema.md section 3`). An entry whose kind is not the one its key is for counts
for nobody. The deferred `timer` and `vote_session` maps are declared there too, and nothing writes
them.

**Whose reaction an entry is.** Any member can write any key of the map. So an entry counts only
when its last write resolves to the user its key names (`TOILE-FEAT-116`,
`ambre-spec-op-authorship.md`, `AUTHOR-039`). An entry another member wrote under the key of
someone else counts for no one.

**The value** (`ambre-bus`):

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reaction {
    pub kind: ReactionKind, // an emoji or a vote
    pub ts:   Instant<Authored>,    // no reader uses it
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReactionCounts {
    pub emoji:      Vec<(Emoji, Count<Reactions>)>, // sorted, so the chip order is stable
    pub vote_total: VoteTotal,
    pub vote_count: Count<Votes>,
}
```

**Command** (`ambre-bus`): `ToggleReaction { targets, kind }`, one press on an emoji or on the vote.
It refuses the whole command when one target is gone, and commits once.

**Why a reaction leaves no undo item.** A teammate reads a reaction at once, as a comment. An undo
that withdraws it is a deletion nobody asked for. So the commit carries the origin the history
excludes, the origin of a comment (`TOILE-FEAT-023`, `TOILE-FEAT-017`). A user withdraws a
reaction by the same press again. The owner ruled it on 2026-12-10.

**Event** (`ambre-bus`): `ReactionsUpdated(target)`.

**Steps, when a user reacts:**

1. stop when no canonical identity is known: there is no key to write under (`TOILE-FEAT-021`);
2. refuse a target the board no longer holds, so nothing is written for a deleted element
   (`TOILE-FEAT-060`);
3. when a target lacks this emoji or this vote of the user, write it there and leave the targets
   that hold it (`TOILE-FEAT-063`). When every target holds it, delete it from all
   (`TOILE-FEAT-133`);
4. commit once, and emit the event of each target written (`TOILE-FEAT-062`, `TOILE-FEAT-067`).

**A key another member wrote first.** Loro keeps the writer of a value that does not change. A
member who wrote the very bytes of Alice's vote under her key would make it count for nobody. So
the write then stores another `ts`, and the entry is hers on every board (`TOILE-FEAT-116`).

An encode failure between 3 and 4 answers a typed write failure, which the caller can tell from a
reaction that landed (`TOILE-FEAT-064`). Step 1 stays silent, and for its own reason: no picker
opens before an identity is known, so there is no gesture to explain (`TOILE-FEAT-021`).

**Steps, when the board is derived:**

1. walk the reactions map once, and split each key on its first separator to recover the target;
2. skip a target the visible set does not hold, which is what drops a deleted one
   (`TOILE-FEAT-010`);
3. fold each entry into its target's counts: one per emoji, and a signed total plus a voter count.

A single-target count takes the same path over the target's key prefix, and checks that the element
still exists first (`TOILE-FEAT-056`). That is a second guard, on a different condition, with no
caller outside its test (section 6).

**Code:**

* `crates/ambre-toile/src/logic/state/reactions.rs` -- the write, the two derivations and the count;
* `ui/reactions.rs` -- the badge pass;
* `ui/menu.rs` -- the picker's command ids and their resolution against the selection.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| one of the four emoji, in the bar, the menu, the panel or the quick sheet | places that emoji on every selected element (`TOILE-UI-081`, `TOILE-UI-563`) |
| the same entry again | takes this user's own emoji back from every selected element (`TOILE-UI-300`) |
| the emoji the user has on every selected element | reads pressed (`TOILE-UI-571`) |
| Vote, over one note, in the same places | adds the vote of the user, or takes it back (`TOILE-UI-581`) |
| any change to a count | repaints the badge row of that element (`TOILE-FEAT-067`) |

**The badges.** One chip per emoji, the glyph then its count, laid left to right under the element's
bottom edge. Votes collapse into one trailing chip: an arrow up, then the number of voters. The
row paints above the board and above the presence overlay
(`features/ambre-spec-toile-presence.md section 4`), in edit mode and in presentation alike.

**The vote chip.** The chip shows how many members voted, and takes the accent when the user is one
of them (`TOILE-UI-304`). Each vote counts once whatever weight its entry claims, so a modified
client adds one vote at most. The signed total stays derived (`TOILE-FEAT-059`), and nothing shows
it. A reader sees the chip and has no control that votes (`CHROME-696`). The owner asked for the
vote on 2026-12-26.

**The picker is four emoji.** They are fixed command ids in the registry, so they render,
resolve and are tested like every other menu entry
(`features/ambre-spec-toile-menus.md section 3`). A browser over the whole emoji set is not built.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| One flat map keyed by target and user together | a sub-map per target, created by the first reactor | two users reacting at once on a fresh element create two rival containers and the merge keeps one. The root map always exists, so the flat shape writes two keys and both survive; ids never contain the separator, so the target is recovered by splitting |
| Keyed by `Id<User>`, never `PeerID` | keying by the writing peer | a per-session key would let one user count twice and would strand the entry on the next session. A reaction is a decision by a person, and it must survive a reload, a key rotation and a second device |
| The count is derived, never stored | a counter per emoji, incremented on write | a stored count is a second truth that drifts the first time a write is lost or replayed. Deriving it costs one pass and can be wrong in one place only |
| A vote has its own key | one entry for the emoji and the vote of a user | a member who voted, then sent a thumb, would lose the vote without a word, and the total of the group would be wrong. The owner ruled it on 2026-12-26 |
| The same press again takes a reaction back | an entry that clears it | Murmure works so, and the clear entry was one more to find. The owner ruled it on 2026-12-26 |
| A deleted target keeps its entries | deleting the entries with their target | the delete may be undone, and destroying data on a read is how a concurrent edit loses work. The entries are skipped at derivation and reclaimed by compaction |
| A reaction leaves no undo item, as a comment | a reaction as an undo item | a teammate has read it, so an undo would withdraw what others already saw. The same press again withdraws it on purpose (`features/ambre-spec-toile-comments.md section 3`) |
| The picker is four fixed emoji | a full emoji browser | a workshop needs agreement, approval and applause, not a search field. Four ids are four registry commands, tested like the rest of the menu |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The facilitation layer is a design** (`TOILE-FEAT-024`, `TOILE-FEAT-025`). A shared timer and a
  facilitated vote session are shared intent, so they are CRDT and their containers are declared. The
  Story that would build them is the last one of its epic. A vote cap can only be advisory, like
  a lock: a modified client can
  overspend, and the relay cannot arbitrate (`features/ambre-spec-toile-engine.md section 3`).
* **A reaction carries a timestamp nothing reads** (`ts`). The picker sends no time, because no reader
  asks for one.
* **The single-target count has no caller.** It is `pub`, tested, and named nowhere else in the
  workspace. The badge pass reads the derived map instead (`TOILE-FEAT-056`).
* **An entry that will not decode is skipped at derivation.** Nothing says so on screen: the badge
  simply counts one person fewer than reacted. The write side now answers a typed failure
  (`TOILE-FEAT-064`); the read side still drops in silence.
* **A badge row is never placed around its neighbours.** Chips paint under the element whatever else
  is there, so two elements a chip-row apart overlap their badges.
* **Nothing bounds the reactions map.** A board reacted to for a year keeps every entry, including
  those of deleted targets, until a compaction nobody triggers.
