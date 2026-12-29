# AMBRE -- FEATURE: ELEMENT STYLES

**Type:** Vertical (feature)

> A user picks a colour, a border, a thickness, a font, and the selection takes it. A panel at the
> side has everything; a small bar above the selection has what is used most.

Each field of the style of an element is written alone. Two users who change two fields of one element
at the same moment both keep their change. A run and a paragraph of its text may hold a look
of their own over it (`features/ambre-spec-toile-text-editing.md`).

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. That each field is a register of its own is the
format's rule (`TOILE-018`), and why the whole style is not one is in
`ambre-spec-toile-schema.md section 6`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-067` | `INV` | A style edit MUST write the fields it changes and no other. | this spec section 3, ruled by the owner on 2026-12-26; `TOILE-018` | `ambre_toile::logic::document::style_keys::tests::each_field_has_a_key_of_its_own` -- one changed field writes one key; `ambre_toile::logic::convergence_tests::two_fields_changed_at_once_both_stay` -- an edit that wrote another field would take the change of the other user away | none | verified |
| `TOILE-163` | `CONC` | Two users who change two fields of one style at the same moment MUST both keep their change. | this spec section 2, ruled by the owner on 2026-12-26; `TOILE-018` | `ambre_toile::logic::convergence_tests::two_fields_changed_at_once_both_stay` -- the fill, the border and the slant, on a shape and on an arrow, then an undo that takes back the field of its user alone; `ambre_toile::ui::view::driver::view_tests::two_panels_written_at_once_keep_both_fields` -- from the controls of two panels; proptest -- `ambre_toile::logic::convergence_tests::two_peers_converge` | none | verified |
| `TOILE-UI-399` | `INV` | A text size MUST read as at most 4000 points, the presentation cap: a stored or received size past it reads as 4000. | this spec section 3; `CANVAS-088` | `ambre_toile::message::tests::a_size_choice_past_the_cap_reads_as_the_cap` -- a million points and 4001 decode as 4000, and a size in range keeps its bytes; type-level -- `FontSizeChoice` holds a `FontSize`, itself at most 4000, so no local input names more | none | verified |
| `TOILE-UI-069` | `INV` | Neither surface MUST hold an authoritative style: both MUST re-derive from the selection and what is painted. | this spec section 3 | type-level -- both models are functions of the selection and the painted set returning a fresh value, so there is no field a style could survive a selection change in | none | verified |
| `TOILE-UI-066` | `OBS` | The panel MUST report a field that differs across the selection as mixed, rather than showing one member's value as shared. | this spec section 3 | `ambre_toile::ui::style::tests::differing_fill_flags_only_fill_mixed` -- the fill flag; `ambre_toile::ui::style::tests::differing_stroke_width_and_opacity_flag_both` -- two more; `ambre_toile::ui::style::tests::differing_text_decorations_flag_underline_and_strikethrough` -- the two decorations; `ambre_toile::ui::style::tests::a_mixed_field_stays_mixed` -- a later agreeing pair never clears the mix | none | verified |
| `TOILE-UI-161` | `OBS` | The panel MUST report a field that agrees across the selection as a value, never as mixed. | this spec section 3 | `ambre_toile::ui::style::tests::differing_fill_flags_only_fill_mixed` -- the three fields that agree stay unflagged; `ambre_toile::ui::style::tests::identical_elements_are_not_mixed` -- no flag at all on a uniform pair; `ambre_toile::ui::style::tests::two_elements_on_the_default_family_are_not_mixed` -- a fresh element and one the picker reset to the default agree | none | verified |
| `TOILE-UI-162` | `OBS` | A selection of one MUST show that element's style with nothing mixed. | this spec section 3 | `ambre_toile::ui::style::tests::single_element_shows_its_style_with_no_mixed` -- the base is the element's own style and no flag is raised | none | verified |
| `TOILE-UI-397` | `OBS` | The font field MUST name the family of the selection and the size it draws, in points. An element that names no family MUST read the default face by its name, and only the open list MUST mark that entry as the default. | this spec section 3, the default face | `ambre_toile::ui::style::tests::the_font_field_reads_the_face_and_the_size_it_draws` -- the size a fresh rectangle draws, a named size, and none for two sizes; `ambre_toile::tests::chrome_ui::the_font_field_reads_the_face_and_the_size_it_draws` -- wasm tier: the closed field of a fresh rectangle reads `Noto Sans` and `10.5`, and the open lists keep `Noto Sans (default)` and `Auto`; `ambre_toile::ui::style::tests::an_element_with_no_family_shows_the_default_entry` -- the list entry of a fresh element and of the default pick; `::an_element_set_to_sans_shows_sans` -- an explicit Sans reads "Noto Sans", never the default entry | none | verified |
| `TOILE-UI-453` | `OBS` | The font field of the panel MUST show the family, then the size, side by side. A family name too long for its share MUST end in an ellipsis, never under the size. | this spec section 3, the default face; `CHROME-493` | `ambre_toile::tests::chrome_ui::the_font_field_shows_the_family_before_the_size` -- wasm tier under the shell and token sheets, the panel at its default width: the family of a fresh rectangle ends before its size starts, and both sit inside the field | none | verified |
| `TOILE-UI-461` | `OBS` | A plain field of the panel MUST set its unit apart from its number by a space, as `2 px` and `100 %`. | this spec section 3 | `ambre_toile::tests::chrome_ui::a_plain_field_sets_its_unit_apart_from_its_number` -- wasm tier, under the theme and the shell stylesheet: in each plain field of a shape, the unit starts at least 3 px after the number | none | verified |
| `TOILE-UI-163` | `OBS` | The panel MUST show nothing when no selected element resolves. | this spec section 3 | `ambre_toile::ui::style::tests::empty_selection_has_no_model` -- no model for an empty selection; `ambre_toile::ui::style::tests::unresolved_selection_has_no_model` -- none for an id the painted set does not hold | none | verified |
| `TOILE-UI-164` | `OBS` | The bar MUST report every field it edits as mixed when it differs across the selection. | this spec section 6 | `ambre_toile::ui::floatbar::tests::bar_reports_every_edited_field_mixed` -- it folds two elements differing on the colour, the family, the size and the four decorations and reads every flag back set | none | verified |
| `TOILE-UI-165` | `OBS` | The bar MUST show the selection's fill when every member shares it. | this spec section 4 | `ambre_toile::ui::floatbar::tests::common_fill_survives_when_shared` -- the shared colour reaches the swatch | none | verified |
| `TOILE-UI-166` | `OBS` | The bar MUST show no fill when the selection's fills differ. | this spec section 4 | `ambre_toile::ui::floatbar::tests::common_fill_is_none_when_mixed` -- the swatch is empty for two different fills | none | verified |
| `TOILE-UI-068` | `OBS` | The bar MUST sit at the midpoint of the selection's top edge. | this spec section 4; `research/ambre-toile-open-choices-study.md` section 2, the bar of Miro | `ambre_toile::ui::floatbar::tests::anchor_is_top_edge_midpoint_in_screen_space` -- both coordinates against a hand-computed midpoint | none | verified |
| `TOILE-UI-167` | `OBS` | A multi-selection MUST anchor the bar to the union of its members' boxes. | this spec section 4; `research/ambre-toile-open-choices-study.md` section 2, the bar of Miro | `ambre_toile::ui::floatbar::tests::union_bounds_anchor_a_multi_selection` -- the anchor of a two-element selection is the union's top-edge midpoint | none | verified |
| `TOILE-UI-168` | `OBS` | The anchor MUST be in the units the page positions with, not the units the canvas draws in. | this spec section 4 | `ambre_toile::ui::floatbar::tests::the_canvas_offset_applies_to_the_anchor` -- the anchor after the canvas offset, the canvas drawing in CSS pixels (`CANVAS-032`) | none | verified |
| `TOILE-UI-169` | `OBS` | The bar MUST hide when no selected element resolves. | this spec section 4 | `ambre_toile::ui::floatbar::tests::empty_selection_hides_bar` -- nothing is published for an empty selection; `ambre_toile::ui::floatbar::tests::unresolved_selection_hides_bar` -- none for an id the painted set does not hold | none | verified |
| `TOILE-UI-170` | `OBS` | The bar MUST hide while a move, a resize or a rotate is in flight, so it does not follow the preview. | this spec section 6; `research/ambre-toile-open-choices-study.md` section 2, the bar of Miro | `ambre_toile::ui::view::driver::view_tests::the_bar_hides_during_a_move` -- it reads the bar the view would publish before, during and after a move drag | none | verified |
| `TOILE-UI-596` | `OBS` | The bar MUST lie whole inside the canvas, whatever part of the selection shows. | this spec section 4; `CHROME-338` | `ambre_app::shell::toile_edges::the_bar_and_its_lists_stay_inside_the_window` -- wasm tier under the stylesheet, a frame at each edge and taller than the window | none | verified |
| `TOILE-UI-597` | `OBS` | The bar MUST hide while the canvas shows no part of the selection. | this spec section 4; `TOILE-UI-596` | `ambre_toile::ui::floatbar::tests::a_selection_out_of_view_hides_the_bar`; `ambre_toile::ui::view::driver::view_tests::the_bar_leaves_with_its_selection` -- a scroll away and back | none | verified |
| `TOILE-UI-598` | `OBS` | Each list a button of the bar opens MUST lie whole inside the window. | this spec section 4; `TOILE-UI-596` | `ambre_app::shell::toile_edges::the_bar_and_its_lists_stay_inside_the_window`; `ambre_app::shell::toile_edges::a_list_of_the_bar_has_room_for_a_wider_face` -- wasm tier, the fill, the stroke and the reactions, in both languages | none | verified |
| `TOILE-UI-602` | `OBS` | The bar and the panel MUST keep their elements when the user selects another element of the same kind. | this spec section 4; `TOILE-UI-596` | `ambre_app::shell::toile_edges::the_bar_and_the_panel_keep_their_buttons_over_another_shape` -- wasm tier, two presses on the board | none | verified |
| `TOILE-UI-606` | `OBS` | An entry of the bar MUST keep its button while it shows, whatever entry comes or goes beside it. | this spec section 4; `TOILE-UI-602`; `CHROME-753` | `ambre_toile::ui::bar_entries::tests::an_entry_stands_once_and_a_line_between_two_parts`; `ambre_toile::ui::bar_entries::tests::a_mixed_colour_adds_its_word_alone`; `ambre_app::shell::toile_edges::an_entry_of_the_bar_stays_while_others_come_and_go` -- wasm tier, Lock then Unlock | none | verified |
| `TOILE-UI-603` | `OBS` | The panel and the bar MUST describe a selection only once the data of each of its elements has come. | this spec section 4; `TOILE-UI-602` | `ambre_toile::ui::view::driver::view_tests::the_panel_and_the_bar_wait_for_each_selected_element`; `ambre_belt::toile::tests::combine::two_shapes_become_one_that_moves_with_its_ink` -- browser tier, a press on the bar right after a select-all | none | verified |
| `TOILE-UI-171` | `OBS` | The bar MUST offer group, ungroup, lock and unlock according to what is selected. | this spec section 4; `research/ambre-toile-open-choices-study.md` section 3, ruled by the owner on 2026-12-10 | not built | unbuilt -- lands with the `Toile takes the open product choices the owner ruled` Story (`ambre-roadmap.md` V1). The code holds the rule the owner replaced | unimplemented |
| `TOILE-UI-070` | `OBS` | Both surfaces MUST read the whole selection, not the part on screen. | this spec section 6 | `ambre_toile::ui::style::tests::off_screen_selection_contributes_its_style` -- an off-screen member's differing fill still flags mixed; `ambre_toile::logic::convergence_tests::selection_data_includes_offscreen_elements` -- Logic answers the whole selection | none | verified |
| `TOILE-UI-071` | `IO` | A style written by an older build MUST read as it was, and an edit MUST change its own field alone. | this spec section 3, ruled by the owner on 2026-12-26; `SCHEMA-018` | `ambre_toile::logic::document::schema::tests::two_peers_migrating_a_version_4_board_keep_both_style_edits` -- two peers migrate at once, each changes a field, and the edit of a third one still at version 4 arrives; `ambre_toile::logic::document::style_keys::tests::an_older_register_is_the_base_of_its_fields`; `ambre_toile::message::tests::a_style_round_trips_through_its_version`; `::a_style_from_an_unknown_layout_is_reported` -- reported, never reset in silence | none | verified |
| `TOILE-UI-439` | `INV` | A rectangle MUST be born with corners of a 10 px radius, and a note and an ellipse with square corners. A stored corner MUST keep its value. | this spec section 3, corners at birth | `ambre_toile::message::tests::a_rectangle_is_born_with_rounded_corners` -- the birth style of each kind, and the decode fallback keeps square corners | none | verified |

### 1.2 Restyle the selection from the panel

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-172` | `POST` | A panel edit MUST leave every field it did not edit as each element holds it. | this spec section 3; `CHROME-688` | `ambre_toile::message::panel_edit::tests::a_panel_edit_keeps_every_field_it_did_not_edit` -- each edit writes its field, clamped to its range, and the test reads every other field back, a family the picker cannot name included | none | verified |
| `TOILE-UI-173` | `POST` | An edit of a field the panel reported as mixed MUST make that field uniform, and no other. | this spec section 2; `CHROME-688` | `ambre_toile::ui::view::driver::view_tests::an_edit_of_a_mixed_field_leaves_the_other_mixed_fields` -- two elements that differ in their fill and their width take one width, and each keeps its fill | none | verified |
| `TOILE-UI-174` | `POST` | A restyle MUST NOT overwrite an attribute the surface does not show. | this spec section 6 | `ambre_toile::logic::state::elements::inner_tests::a_restyle_preserves_the_fields_no_surface_shows` -- it restyles two members seeded with differing corner, shadow, font, ink, alignment and place, and reads each back keeping its own | none | verified |
| `TOILE-UI-175` | `POST` | A restyle over a whole selection MUST undo as one step. | this spec section 3 | `ambre_toile::logic::convergence_tests::a_restyle_over_a_selection_is_one_undo_item` | none | verified |
| `TOILE-UI-176` | `FRAME` | A restyle MUST NOT change what is selected. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_panel_restyle_names_every_member_and_keeps_the_selection` | none | verified |
| `TOILE-UI-540` | `POST` | An edit of the panel or of the bar MUST go to what the surface showed at the press, though the selection changed since. | this spec section 3; `CHROME-688`; `CHROME-689` | `ambre_toile::ui::view::driver::view_tests::a_held_write_goes_to_the_shape_it_was_made_on` -- another shape selected, then none; `ambre_toile::ui::view::driver::view_tests::text::a_look_of_letters_ends_with_their_editor`; `ambre_toile::ui::burst_form_state::tests::held_writes_join_by_the_elements_they_name`; `ambre_toile::chrome_text::a_held_look_names_the_shape_it_was_made_on` -- wasm tier, a swatch and a drag in the colour wheel; `ambre_belt::toile::tests::a_colour_stays_on_the_shape_selected_at_the_press` -- browser tier, two real presses in one sequence; `ambre_toile::ui::burst_form_state::tests::a_burst_leaves_once_with_the_last_value_of_each_shape` | none | verified |
| `TOILE-UI-182` | `FRAME` | A restyle MUST NOT drop the locked members before it is sent: the refusal belongs to the write (`TOILE-033`). | this spec section 5 | `ambre_toile::ui::view::driver::view_tests::a_panel_restyle_names_every_member_and_keeps_the_selection` -- a locked member is named in the command the view builds | none | verified |

### 1.3 Change one field from the floating bar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-019` | `POST` | A bar edit MUST overwrite exactly the field it carries. | this spec section 3 | `ambre_toile::ui::floatbar::tests::text_edit_touches_only_its_field` -- a decoration toggle leaves the other three, the fill, the colour and the size intact; `ambre_toile::message::panel_edit::tests::a_panel_edit_keeps_every_field_it_did_not_edit` -- a fill edit leaves the whole text style intact | none | verified |
| `TOILE-UI-177` | `POST` | The bold toggle MUST write the two weights the renderer reads. | this spec section 3 | `ambre_toile::ui::floatbar::tests::style_edit_field_mappings` -- both weights off the toggle | none | verified |
| `TOILE-UI-178` | `POST` | Resetting the family MUST write a style that names no family and draws in the default face. | this spec section 3 | `ambre_toile::ui::floatbar::tests::style_edit_field_mappings` -- the reset writes no family and resolves to the default face, and a chosen family, Sans included, writes its own | none | verified |
| `TOILE-UI-179` | `POST` | Two quick edits of the bar or of the panel MUST compose, the second sent before the board answers the first. | this spec section 3; `CHROME-688` | `ambre_toile::ui::view::driver::view_tests::two_look_edits_written_before_an_answer_compose` -- five edits over two elements and two over an arrow, each sent before any answer | none | verified |
| `TOILE-UI-180` | `FAIL` | A size the control cannot mean MUST be refused, not turned into the automatic size. | this spec section 6 | `ambre_toile::ui::floatbar::tests::style_edit_field_mappings` -- a negative size does not decode and changes nothing, and Auto lands as the automatic size | none | verified |
| `TOILE-UI-181` | `FRAME` | A bar edit MUST NOT change what is selected. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::two_look_edits_written_before_an_answer_compose` | none | verified |
| `TOILE-UI-419` | `POST` | The floating bar's Delete button MUST report the command id the context menu's Delete entry carries. | this spec section 3 | `ambre_toile::tests::chrome_ui::selection_toolbar_delete_fires_command` -- wasm tier: a click on the mounted bar's Delete button reports `menu::DELETE` | none | verified |
| `TOILE-UI-591` | `POST` | Over a selection a lock holds, each control that writes it MUST be off in the panel and left out of the bar, all but Unlock. | this spec section 4; `TOILE-UI-126`; `TOILE-033` | `ambre_toile::tests::chrome_off::the_panel_of_a_locked_shape_is_off` -- wasm tier: each button and field of the shape, of the text and of the order, then the unlock that gives them back; `ambre_toile::tests::chrome_off::the_bar_of_a_locked_shape_offers_no_write` -- wasm tier; `ambre_toile::ui::panel::tests::a_locked_element_offers_neither_its_text_nor_its_link` | none | verified |

* **Budget.** the view-state update under 0.5 ms, one row of `ambre-spec-budgets.md section 2`. Both models
  are a fold over the selection, and the bar's screen position is recomputed every frame inside that figure.
  Neither has a bench.
* **Boundary.** none: both surfaces are chrome on the UI thread, where `UI-THREAD-004` bans a network,
  crypto or persistence path. The value they emit enters the document and leaves as bytes the Sync
  worker seals (`ZK-001`).
* **Verification.** 43 `verified`, 1 `unimplemented`. What holds is the read: the base value, the
  flags, the anchor, the one-field mapping, and a selection read whole (`TOILE-UI-070`). The write
  holds: each surface writes one field, a restyle undoes as one step, and two bar edits compose. A
  style of an older board stays readable (`TOILE-UI-071`). The lock itself is `TOILE-033`.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| makes a shape red | makes the same shape blue | one of the two colours | the same colour on both screens (`TOILE-228`) | `logic::convergence_tests::one_field_written_twice_at_once_keeps_one_value` |
| makes a shape red | thickens its border at the same moment | both fields | a red shape with a thick border, on both screens (`TOILE-163`) | `logic::convergence_tests::two_fields_changed_at_once_both_stay` |
| makes a shape bold from the bar | changes its fill from the bar at the same moment | both edits, each having touched its own field | both changes (`TOILE-163`), though the bar showed an older style (`CHROME-688`) | `ui::view::driver::view_tests::a_panel_write_keeps_the_field_a_peer_just_wrote` |
| selects two shapes of different colours | watches | nothing: a selection is not shared | a mixed indicator on the fill, and the shared fields as values (`TOILE-UI-066`) | `ui::style::tests::differing_fill_flags_only_fill_mixed` |
| changes the thickness of a selection whose members differ | watches | the new thickness on every member | the same thickness on every element, and each its own fill, border colour and text (`TOILE-UI-173`, `TOILE-UI-174`) | `ui::view::driver::view_tests::an_edit_of_a_mixed_field_leaves_the_other_mixed_fields` |
| recolours two cards differing only in corner radius | watches | the new fill on every member, the corner kept | each card keeps its own corner radius (`TOILE-UI-174`) | `elements::inner_tests::a_restyle_preserves_the_fields_no_surface_shows` |

---

## 3. MODEL

**Containers.** One key per field, in the map of the element or of the arrow, for a field that
differs from the default look (`ambre-spec-toile-schema.md section 3`, `TOILE-018`).

**The value** (`ambre-bus`). Fill and border are optional, so "no fill" is representable. The text colour is
separate from the fill, because on a note the fill is the card:

```rust
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct ElementStyle {
    pub fill:       Option<Rgba>,  // None = no fill
    pub stroke:     Option<Rgba>,
    pub stroke_w:   Px<StoredBoard>,
    pub opacity:    Bounded<Opacity>,    // 0.0 ..= 1.0
    pub corner:     Px<StoredBoard>,     // corner radius
    pub font:       FontSpec,      // family, size (points), weight, italic, underline, strikethrough
    pub shadow:     Option<Shadow>,
    pub text_color: Option<Rgba>,  // None = the kind's default ink
    pub align:      Option<TextAlign>,  // None = as the host sets one
    pub place:      Option<CellVAlign>, // the place of the text in height
}
```

**Command** (`ambre-bus`): `RestyleElements { ids, edits }`, the changed fields over a whole selection,
one undo item. The engine lays each field over the style each element holds, then writes the fields that
changed (`TOILE-UI-067`). A control of the text sends `FormatText { ids, edit }` instead, which also
clears the field from the runs and the paragraphs (`TOILE-UI-502`).

**The two models.** Both fold the selection into a base -- the first resolved element's whole
style -- plus one difference flag per tracked field. A text adds the looks of its runs to the fold, so a
text with one bold word reads as mixed (`TOILE-UI-513`):

Both surfaces only show the base. Each control writes the field the user changed (`CHROME-688`,
`TOILE-UI-174`).

**Steps, when either surface edits a field:**

1. resolve the selected identities against what is painted, and stop when none resolve;
2. fold their styles into a base and a set of difference flags (`TOILE-UI-066`);
3. in the panel, let a burst wait, the last edit of each field, with the identities it was made on;
4. send the changed fields over those identities (`TOILE-UI-540`);
5. the locked members are refused by the engine, not filtered by the surface (`TOILE-UI-182`).

**Per-kind defaults.** Each kind is born with a look of its own, which is the default look of the format
(`TOILE-372`). A note is born a plain yellow card with no border and square corners. The
automatic
size makes its body track the card (`features/ambre-spec-toile-elements.md`,
`features/ambre-spec-toile-text-editing.md`).

**Corners at birth.** A rectangle is born with corners of a 10 px radius (`TOILE-UI-439`). A note is
born square, so the corner tells a shape from a note at a glance, where both are filled boxes. The
owner ruled the 10 px radius on 2026-12-10. The style of an element drawn before states its
corner, so it keeps its own. A rectangle an import lands keeps the corners its file draws.

**The ink of a label.** A label with no ink of its own takes a dark shade of the hue of its fill.
The words then read as part of the card. The four fills of the panel take these inks:

| Fill | Ink | Contrast |
| :--- | :--- | ---: |
| apricot `#fbe7d2` | `#5b3412` | 9.0 to 1 |
| blue `#dbe9f7` | `#1d3c63` | 9.1 to 1 |
| lemon `#fff3a8` | `#4a4020` | 9.1 to 1 |
| green `#dff0e3` | `#1f4a2b` | 8.5 to 1 |

Each ink reads well above the 4.5 to 1 that WCAG 2.2 SC 1.4.3 asks of body text. Any other fill
takes a shade of its hue held to that floor (`features/ambre-spec-toile-elements.md section 3`, `TOILE-311`).
The owner kept the four inks on 2026-12-10.

**The default face.** An element that names no family draws in the base face of the canvas, Noto
Sans. The closed field names that face, and the open list marks its entry as the default. So a user
knows which face is drawn (`TOILE-UI-397`). The family and the size share one field. A name too long
for its share ends in an ellipsis, so the size always reads whole (`TOILE-UI-453`).

**The size the field reads.** The closed field reads the size the selection draws, in points, as
the size list names them. An automatic size reads as the size the box gives it. A shape label
reads 10.5 points, and a note the size that tracks its card. A note body that shrinks to fit its card
(`TOILE-UI-448`) draws smaller than the field reads.

Two elements that draw at different sizes read no size. The open list still marks `Auto` as the
current entry (`TOILE-UI-397`).

**Code:**

* `crates/ambre-toile/src/ui/style.rs` -- the panel's fold and its difference flags;
* `ui/floatbar.rs` -- the bar's anchor and its flags;
* `message/panel_edit.rs` -- the one-field edits of both surfaces;
* `chrome/style.rs`, `chrome/floatbar.rs` -- the two surfaces themselves;
* `logic/document/style_keys.rs` -- the keys, the default look and the write of the changed fields;
* `logic/state/elements.rs` -- the command over a selection and its lock refusal.

---

## 4. SURFACE

| Surface | Holds |
|---|---|
| the side panel, shown on a non-empty selection (`CHROME-164`) | fill, border, thickness, opacity; a text block with colour, family, size, the four decorations, the alignment, the place and the lists; the four stacking actions and lock (`features/ambre-spec-toile-z-order.md`) |
| the floating bar, above the selection | fill and border, the entry of the text, the combinations over several elements (`TOILE-FEAT-018`), then duplicate, the stacking, lock and delete (`CHROME-338`), after the split of a note right after its paste (`TOILE-UI-532`); over a text under edit, the controls of the text (`TOILE-UI-516`). A lock leaves Unlock and the reactions alone (`TOILE-UI-591`) |
| the colour chooser, used by both (`CHROME-252`) | a swatch grid on the application palette, plus a custom hue and alpha picker |

**Where the bar sits.** Anchored to the midpoint of the selection's top edge, in screen space, and recomputed
from the camera every frame. So it tracks a pan and a zoom without lag. A multi-selection anchors to the union
box (`TOILE-UI-068`, `TOILE-UI-167`).

**What the bar folds.** Every field it edits: a colour every member shares reaches the swatch, and a
divergence empties it (`TOILE-UI-165`, `TOILE-UI-166`). A field that differs across the selection carries
a mixed flag (`TOILE-UI-164`), so the bar never shows one member's value as the selection's.

**The size control's "Auto" entry** maps to the automatic size, and choosing a number sets an explicit
size that overrides it (`features/ambre-spec-toile-text-editing.md`). A free text has no card, so it
draws an automatic size at the default 12 points. The board stores automatic as zero points, and a
negative number is refused, not clamped to it (`TOILE-UI-180`). The style holds points, the unit of
the control. The board lays them out at 96/72 world px per point, as Trame and Prose do.

**The two surfaces overlap on purpose**, and the bar is a subset. Every action on it exists in the panel or
the menus, so the three can never offer different behaviour for the same name
(`features/ambre-spec-toile-menus.md`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| One register per field | one whole value per element | of two changes made at once, it drops one, and its user sees their work vanish. The mixture that remains is what each user asked for. The owner ruled it on 2026-12-26 |
| A differing field is reported, not resolved | showing the first member's value | it makes the user believe they are seeing the selection. A mixed indicator is the honest answer, and it is what every other suite shows |
| Both surfaces send the changed field alone | a whole style built on what the surface shows | what it shows is late. The second of two quick edits, or an edit just after a peer's, would write the older value of every other field back |
| The text colour is separate from the fill | reusing the fill for the text | on a note the fill is the card and the body is drawn over it, so one field cannot be both |
| The fill and the border are optional | a colour with a zero alpha | "no fill" is a real style on a whiteboard -- an outline over something else -- and a sentinel colour cannot express it |
| The surfaces hold no style | caching the model across selections | two copies of the selection's look drift the moment a remote change arrives, and the drift shows as a control that disagrees with the board |
| The lock is enforced by the engine | filtering the locked members before sending | the surfaces would each need the rule, and a third surface would need it again. One refusal, at the write |

---

## 6. NOT BUILT, AND NOT YET RULED

* **Nothing bounds a thickness or a shadow.** The panel accepts what the control offers, and no rule
  caps a border width or a shadow extent against the element it decorates.
