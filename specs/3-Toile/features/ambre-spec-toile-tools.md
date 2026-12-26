# AMBRE -- FEATURE: THE TOOLS

**Type:** Vertical (feature)

> A user picks a tool and the board obeys one rule: the gesture shows what it will make, and the
> release makes it once. `Escape` takes it back and re-arms Select.

One state machine owns the active tool, and it is the only place a gesture turns into a command.
There is no two-peer table below: how each command converges is stated by the feature that owns
it.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-036` | `INV` | Exactly one tool MUST be active on the board. | this spec section 2 | type-level -- the machine holds one `ambre_toile::ui::tool::Tool` and every arm replaces it, so a second active tool has nowhere to live | none | verified |
| `TOILE-UI-243` | `INV` | The board MUST NOT let the active tool reach the Logic thread: it decides what a pointer event means, and nothing more. | this spec section 4; `UI-THREAD-004` | type-level -- no `ToileCommand` carries a tool, and a tool `StaticKey<Commands>` is absent from the command-to-application map, so the only thing that crosses is the command a gesture produced | none | verified |
| `TOILE-UI-244` | `INV` | A palette button and its bare key MUST arm the same tool. | this spec section 2; section 3 | `ambre_toile::ui::palette::tests::tool_keys_round_trip_key_to_command_to_tool` -- it walks key to command to tool for every one of them, the chord arming the default note colour where a swatch button arms its own, which is the same tool and not the same colour; `ambre_toile::ui::palette::tests::tool_for_command_maps_every_tool_id` -- the map; `ambre_toile::ui::palette::tests::tool_chords_are_distinct` -- the collisions | none | verified |
| `TOILE-UI-039` | `OBS` | The canvas cursor MUST say what the armed tool will do. | this spec section 3 | `ambre_toile::ui::palette::tests::cursor_reflects_the_active_tool` -- it reads the note cursor, the crosshair, the grab hand and the arrow | none | verified |
| `TOILE-UI-245` | `OBS` | Over a single selection, the cursor MUST follow the hovered handle and tilt with the element. | this spec section 3 | `ambre_toile::ui::palette::tests::resize_cursor_uses_native_keywords_when_axis_aligned` -- the upright case; `ambre_toile::ui::palette::tests::resize_cursor_rotates_continuously_when_the_element_is_rotated` -- the exact angle; `ambre_toile::ui::tool::machine::tests::hover_handle_follows_the_element_rotation` -- the handle the hover picks | none | verified |
| `TOILE-UI-246` | `OBS` | An in-flight drag MUST keep one cursor for the whole gesture, wherever the pointer wanders. | this spec section 3 | `ambre_toile::ui::tool::machine::tests::gesture_cursor_reflects_the_in_flight_drag` -- it reads the cursor each drag opens with; structural -- that it then holds is the construction, since the handle is captured at press and read back unchanged | none | verified |
| `TOILE-UI-410` | `INV` | The note swatches MUST be distinct opaque colours, the default colour first. | this spec section 3 | `ambre_toile::ui::palette::tests::sticky_swatches_lead_with_the_default_and_are_distinct` -- the first swatch is the default fill, no two swatches share a colour, and every alpha is full | none | verified |

### 1.2 Pick a tool

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-247` | `POST` | Arming a tool MUST abandon any gesture in flight on the previous one. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::switching_tools_cancels_in_flight_gesture` -- it arms a shape, presses, switches, and reads the machine idle | none | verified |
| `TOILE-UI-369` | `POST` | Arming a tool MUST emit nothing of the gesture it abandons. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::switching_tools_cancels_in_flight_gesture` -- it reads no preview left after the switch | none | verified |
| `TOILE-UI-248` | `FRAME` | Arming a tool MUST NOT touch the document or the selection. | this spec section 2 | type-level -- the switch returns nothing and holds no document handle, so the only state it can reach is the draft it drops | none | verified |
| `TOILE-UI-040` | `FAIL` | A bare-key tool chord MUST NOT be taken while the user is typing into a field. | this spec section 3 | `ambre_toile::ui::palette::tests::editable_tag_guards_text_entry` -- it holds the decision for a text field and a contenteditable host; `ambre_app::platform::browser::tests::a_key_typed_into_a_field_reads_as_typing` -- a real `keydown` in the browser reaches the reader through its target | none | verified |
| `TOILE-UI-393` | `POST` | Given the board's keyboard pipe holds the focus, no editor is open and no element selected alone takes the character (`TOILE-UI-060`), a bare tool key MUST arm its tool. | this spec section 3; `ambre-spec-text-input.md`, `CHROME-102` | `ambre_toile::ui::view::driver::view_tests::the_pipe_is_typed_text_only_while_an_editor_is_open` -- the board marks its pipe as typed text only while an editor is open, and `CHROME-103` gives a key on that pipe to the keymap; `ambre_toile::ui::view::driver::view_tests::a_tool_letter_is_text_over_one_selected_note` | none | verified |
| `TOILE-UI-394` | `POST` | A tool armed by a key MUST apply to the next press on the board, however soon that press comes. | this spec section 3 | `ambre_belt::toile::tests::a_tool_key_arms_the_press_that_follows_it` -- the key and a drag dispatched in one task, so no frame runs between them, and the drag draws a rectangle | none | verified |
| `TOILE-UI-408` | `POST` | A palette button MUST arm the tool it names. | this spec section 2 | `ambre_toile::tests::chrome_ui::tool_palette_click_switches_active_tool` -- wasm tier: a click on the Pen button writes the Pen tool into the active-tool signal the canvas view reads | none | verified |
| `TOILE-UI-409` | `FAIL` | Given a command id that names no tool, the palette MUST NOT arm a tool. | this spec section 2 | `ambre_toile::ui::palette::tests::tool_for_command_rejects_non_tool_ids` -- the Find opener and an unknown id each resolve to no tool | none | verified |
| `TOILE-UI-450` | `POST` | A press on the Note of the creation bar MUST show its swatches above the bar, where the board leaves them room. | this spec section 2; `ambre-spec-shell.md` (`CHROME-294`) | `ambre_toile::tests::chrome_ui::the_note_swatches_open_above_the_creation_bar` -- wasm tier, under the shell stylesheet and the theme tokens, the swatches end above the Note button | none | verified |

### 1.3 Drag on the board

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-008` | `POST` | A gesture MUST emit exactly one command, on release. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::resize_preview_then_release_emits_exactly_one_command` -- the one command a move-then-release makes; `ambre_toile::ui::tool::machine::tests::click_selects_then_drag_emits_move` -- the move; `ambre_toile::ui::tool::machine::tests::drag_corner_handle_emits_resize` -- the resize; `ambre_toile::ui::tool::machine::tests::drag_rotate_handle_emits_rotate` -- the rotate; `ambre_toile::ui::view::driver::view_tests::gestures::a_drag_of_the_handle_of_a_group_sends_one_rotation`; `ambre_toile::ui::view::driver::view_tests::gestures::a_gesture_sends_its_one_command_on_release` -- a drawing, a move and a resize through the view | none | verified |
| `TOILE-UI-037` | `POST` | A creation tool MUST place what the gesture described. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::shape_drag_emits_create_at_drag_rect` -- the drag rectangle; `ambre_toile::ui::tool::machine::tests::pen_clicks_then_double_click_emits_path` -- the path; `ambre_toile::ui::tool::machine::tests::draw_stream_emits_commit_stroke` -- the stroke; `ambre_toile::ui::tool::machine::tests::connector_anchor_to_anchor_emits_create_connector` -- the two anchors | none | verified |
| `TOILE-UI-249` | `POST` | A press that does not drag MUST fall back to the tool's default size. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::shape_click_uses_default_size` -- the shape; `ambre_toile::ui::tool::machine::tests::sticky_click_creates_sticky_with_empty_text_and_picked_fill` -- the note, and the picked colour riding the tool with it | none | verified |
| `TOILE-UI-250` | `FRAME` | A gesture MUST NOT write while the pointer is down: no command, no history entry, no round trip. | this spec section 2; section 4 | `ambre_toile::ui::tool::machine::tests::resize_preview_then_release_emits_exactly_one_command` -- it reads the intermediate move producing nothing while the live override is already there | none | verified |
| `TOILE-UI-251` | `FAIL` | A press on an element that moves nothing MUST emit no command. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::click_without_movement_emits_no_command` | none | verified |
| `TOILE-UI-547` | `POST` | A press that travels at most 4 pixels on screen, or 8 under a finger, MUST do what a still press does, at every zoom. | this spec section 2; `KINETIC-003` | `ambre_toile::ui::view::driver::view_tests::tremble::a_press_that_trembles_is_a_click` -- an element, a handle and a shape at three zooms; `ambre_toile::ui::view::driver::view_tests::tremble::a_drag_past_the_tremble_follows_the_pointer_from_the_press`; `ambre_toile::ui::view::driver::view_tests::tremble::a_trembling_shift_click_takes_the_element_out`; `ambre_toile::ui::view::driver::view_tests::tremble::a_trembling_finger_moves_nothing` | none | verified |
| `TOILE-UI-252` | `FAIL` | A press on a transform handle that moves nothing MUST emit no command. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::press_on_a_resize_handle_without_movement_emits_no_command` -- the resize; `ambre_toile::ui::tool::machine::tests::press_on_the_rotate_handle_without_movement_emits_no_command` -- the rotate | none | verified |
| `TOILE-UI-253` | `FAIL` | A connector released anywhere but on a second element MUST emit nothing. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::connector_release_on_empty_emits_nothing` | none | verified |
| `TOILE-UI-254` | `FAIL` | A pen path of fewer than two nodes MUST emit nothing. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::a_pen_finish_on_one_node_emits_nothing` -- the finishing double-click lands a duplicate node, and the count is taken after it is dropped | none | verified |
| `TOILE-UI-407` | `POST` | Resizing a rotated element MUST hold the corner opposite the dragged handle fixed in world space. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::resize_rotated_pins_the_opposite_corner_in_world_space` -- a corner drag at 30 degrees leaves the opposite corner where it was, and at no rotation matches the upright resize | none | verified |
| `TOILE-UI-464` | `POST` | A shape drawn with a creation tool MUST stay on screen from its release until the frame that holds it lands. | this spec section 2; `ambre-spec-budgets.md` section 2 | `ambre_toile::ui::view::driver::view_tests::a_drawn_shape_stays_on_screen_until_its_frame_lands` -- the paint after the release equals the paint of the drag, and the landed shape replaces its draft | none | verified |
| `TOILE-UI-465` | `POST` | Board input that comes before the frame of a creation MUST apply, in order, on a board that holds the created element. | this spec section 2; `ambre-spec-budgets.md` section 2 | `ambre_toile::ui::view::driver::view_tests::a_press_after_a_creation_waits_for_its_frame` -- a click sent before the answer selects the new shape once it lands; `ambre_toile::ui::view::driver::view_tests::an_unanswered_creation_gives_the_input_back` -- a refusal, and a wait past its bound, give the input back; `ambre_belt::toile::tests::a_tool_key_arms_the_press_that_follows_it` -- in the browser, a click in the task of the drag selects the rectangle | none | verified |
| `TOILE-UI-528` | `POST` | Text typed right behind the press or the key that opens an editor MUST land in it, in order, before any frame shows it. | this spec section 2; `TOILE-UI-465` | `ambre_toile::ui::view::driver::view_tests::letters_typed_before_the_editor_opens_land_in_the_new_note`; `ambre_toile::ui::view::driver::view_tests::a_late_answer_loses_no_letter_of_a_new_note` -- the answer comes past the wait of the board; `ambre_toile::ui::view::driver::view_tests::the_key_behind_an_opened_editor_is_text_at_once` -- `Enter` and a double-click on a note that exists; `ambre_toile::ui::view::driver::view_tests::letters_behind_a_deferred_enter_land_in_the_editor_it_opens`; `ambre_toile::ui::view::driver::view_tests::a_refused_note_gives_its_keys_back` -- a refusal ends the wait; `ambre_belt::toile::tests::the_letters_behind_a_new_text_of_a_board_all_land` -- in the browser, no letter is lost right behind the press | none | verified |
| `TOILE-UI-533` | `POST` | A key or a press that comes right behind the one that closes an editor MUST act on the board, as if the editor were gone. | this spec section 2; `TOILE-UI-528` | `ambre_toile::ui::view::driver::view_tests::a_key_behind_the_escape_of_an_editor_reaches_the_board` -- two `Escape` in one frame, then a click; `ambre_toile::ui::view::driver::view_tests::a_key_behind_an_escape_typed_early_reaches_the_board` -- typed before the note shows; `ambre_belt::chrome_shots::tests::the_seed_holds_the_content_of_the_chrome_mockup` -- the same in the browser; `ambre_toile::ui::view::driver::view_tests::a_letter_behind_the_escape_of_an_editor_replaces_the_body` | none | verified |
| `TOILE-UI-554` | `POST` | The shape tool MUST draw each of the nine shapes in the box of the drag. A line MUST join the press to the release, whichever way it goes. | this spec section 2, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::shapes::a_drag_draws_each_shape_and_selects_it` -- the nine over a real board, a corner on the rounded rectangle alone, then the deletion; `ambre_toile::ui::view::driver::view_tests::shapes::a_line_lies_where_it_was_drawn_and_answers_a_click`; `ambre_toile::ui::tool::machine::tests::a_line_runs_from_the_press_to_the_release` -- along an axis, on a click and on the grid; `ambre_toile::message::drawn_shape::tests::a_line_joins_its_two_ends_in_each_direction`; `ambre_toile::message::drawn_shape::tests::a_rounded_rectangle_is_a_rectangle_with_a_corner` | none | verified |
| `TOILE-UI-555` | `POST` | A drawn shape MUST end selected, with Select armed. | this spec section 2, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::shapes::a_drag_draws_each_shape_and_selects_it`; `ambre_belt::toile::tests::shapes::a_diamond_is_picked_drawn_written_in_and_drawn_again` -- in the browser, with letters typed in the new shape | none | verified |
| `TOILE-UI-556` | `POST` | A drawn shape MUST be one undo step, its corner and its turn included. | this spec section 2 | `ambre_toile::ui::view::driver::view_tests::shapes::a_drawn_shape_is_one_undo_step` | none | verified |
| `TOILE-UI-549` | `POST` | A drag with the frame tool MUST draw one frame of that box, select it and arm Select. | this spec section 2, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::slides::a_drag_with_the_frame_tool_draws_one_frame` -- a press, a move and a release over a real board, then the deletion of the frame; `ambre_belt::toile::tests::slides::a_frame_is_drawn_and_a_slide_is_added_from_the_keys` -- browser tier, F and a drag | none | verified |
| `TOILE-UI-550` | `POST` | A click with the frame tool MUST place a frame of the size of the last slide of the show, centred on the click. With no slide, it is 16:9. | this spec section 2, ruled by the owner on 2026-12-26 | `ambre_toile::ui::view::driver::view_tests::slides::a_click_with_the_frame_tool_centres_a_frame`; `ambre_toile::message::slide::tests::a_clicked_frame_takes_the_size_of_the_last_slide` -- with a last slide, with none, and on the grid | none | verified |

### 1.4 Hold `Space` to pan

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-041` | `POST` | Holding `Space` MUST pan, in any tool. | this spec section 3; `features/ambre-spec-toile-viewport.md section 1` | `ambre_toile::ui::view::driver::view_tests::a_space_drag_pans_in_any_tool_and_starts_no_gesture` -- it holds `Space` and drags in four tools, and reads the camera moved | none | verified |
| `TOILE-UI-255` | `FRAME` | A space-drag MUST NOT start the active tool's gesture. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_space_drag_pans_in_any_tool_and_starts_no_gesture` -- it reads no selection and no board write after the drag | none | verified |
| `TOILE-UI-256` | `POST` | Releasing `Space` MUST give the board back to its tool. | this spec section 3 | `ambre_belt::toile::tests::releasing_space_gives_the_board_back_to_its_tool` -- browser tier: a drag with `Space` held pans and selects nothing, and once it is up a click selects the shape where the pan carried it | none | verified |

### 1.5 Cancel a gesture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-009` | `POST` | `Escape` MUST cancel an in-flight gesture without emitting a command. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::escape_reverts_an_armed_creation_tool_to_select` -- it presses with a note armed, escapes, and reads the machine idle and the next click placing nothing; `ambre_toile::ui::view::driver::view_tests::gestures::escape_drops_a_placement_and_gives_select_back` -- through the view | none | verified |
| `TOILE-UI-257` | `POST` | `Escape` on a creation tool MUST re-arm Select. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::escape_reverts_an_armed_creation_tool_to_select` -- the revert; `ambre_toile::ui::view::driver::view_tests::gestures::escape_drops_a_placement_and_gives_select_back` -- through the view | none | verified |
| `TOILE-UI-370` | `POST` | `Escape` MUST report exactly the tool change it made, so the palette follows. | this spec section 2 | `ambre_toile::ui::tool::machine::tests::escape_reverts_an_armed_creation_tool_to_select` -- the report; `ambre_toile::ui::tool::machine::tests::escape_on_the_select_tool_reports_no_tool_change` -- the tool that was already Select | none | verified |
| `TOILE-UI-258` | `FRAME` | `Escape` MUST NOT touch the document. | this spec section 2 | type-level -- the cancel returns whether the tool changed and holds no document handle | none | verified |

### 1.6 Place a note or a text element

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-038` | `POST` | Placing a note or a text element MUST return the board to Select, so the next click does not place another one. | this spec section 3 | `ambre_toile::ui::view::driver::view_tests::a_placed_note_opens_its_editor_and_the_tool_returns_to_select`; `ambre_toile::ui::view::driver::view_tests::a_placed_text_opens_its_editor_and_the_tool_returns_to_select` | none | verified |
| `TOILE-UI-259` | `POST` | Placing a note or a text element MUST open the inline editor on the new element once its id comes back. | this spec section 3; `features/ambre-spec-toile-text-editing.md section 1` | `ambre_toile::ui::view::driver::view_tests::a_placed_note_opens_its_editor_and_the_tool_returns_to_select`; `ambre_toile::ui::view::driver::view_tests::a_placed_text_opens_its_editor_and_the_tool_returns_to_select` -- each answers the create, then the frame, and reads the editor open | none | verified |
| `TOILE-UI-260` | `FRAME` | The revert MUST NOT clear the selection or move the camera: the new element stays selected and ready to type into. | this spec section 3 | structural -- the switch clears the draft, the preview and the overrides, and touches neither the selection nor the camera | none | verified |

### 1.7 Drop a comment thread

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `TOILE-UI-042` | `POST` | The comment tool MUST drop a thread where it clicks, on an element or on empty board. | this spec section 3; `features/ambre-spec-toile-comments.md section 4` | `ambre_toile::ui::tool::machine::tests::the_comment_tool_drops_a_thread_where_it_clicks` -- it reads an element anchor off a click on a note and a point anchor off a click on empty board; `ambre_app::shell::toile_entries::a_comment_is_dropped_opened_resolved_and_found_again` -- wasm tier, a press of the tool on the empty board | none | verified |
| `TOILE-UI-261` | `FRAME` | Dropping a thread MUST NOT change the board: no element is created, moved or selected. | this spec section 3; `features/ambre-spec-toile-comments.md section 4` | `ambre_toile::ui::tool::machine::tests::the_comment_tool_drops_a_thread_where_it_clicks` -- on the outcome it reads back: the drop yields an anchor and never a command, so nothing reaches the document | none | verified |

* **Budget.** the content hit-test and input dispatch under 0.2 ms, one row of
  `ambre-spec-budgets.md section 2`, and the view-state update under 0.5 ms on the same table.
  Neither has a bench. `TOILE-UI-250` keeps the gesture inside them: nothing crosses to the Logic
  thread while the pointer is down.
* **Boundary.** none: the machine is view state on the UI thread, where `UI-THREAD-004` bans a
  network, crypto or persistence path. What it emits is a command; what it streams mid-gesture is
  presence, sealed by the Sync worker like any other frame (`ZK-005`).
* **Verification.** 47 `verified`. What holds is the machine: the modes, the transitions and the
  command each gesture ends in. A `Space` drag pans on the host view, and a placed note or text
  reverts the tool. The browser tier holds the release of `Space` and a press right after a tool
  key.
---

## 2. MODEL

**Containers.** None. The active tool is view state and never leaves the UI thread.

**The tools** (`ambre-toile`):

```rust
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tool {
    #[default]
    Select,             // move, resize, rotate, marquee
    Pen,                // a Bezier path built across clicks
    Sticky(Rgba),       // click-drop a note in the armed colour
    Shape(DrawnShape),  // drag to size one of the nine shapes
    Frame,              // drag a frame, one slide of the show
    Connector,          // drag from one element anchor to another
    Draw,               // freehand: sample, stream, commit on release
    Text,               // click to place a text element
    Comment,            // drop a comment thread (`features/ambre-spec-toile-comments.md`)
    Laser,              // the highlighter: a trail the peers see and the board never keeps
    Hand,               // pan only
}
```

The colour rides the sticky tool, so a click places the note in the picked colour with no
create-then-restyle.

**What each gesture emits.**

| Tool | Gesture | Command on release |
|---|---|---|
| Select | drag the body | `MoveElements` |
| Select | drag a handle | `ResizeElement` or `RotateElement` |
| Select | drag empty board | none: a marquee, resolved locally (`features/ambre-spec-toile-selection.md`) |
| Pen | click, then double-click to close | one `CreateElement` carrying the path |
| Sticky, Text | click | `CreateElement`, then the inline editor opens on the new id |
| Shape | drag, or click | one `DrawShape`, then the board selects the new shape (`TOILE-UI-554`, `TOILE-UI-555`) |
| Frame | drag a rectangle, or click | one `DrawFrame`, then the board selects the new frame (`TOILE-UI-549`, `TOILE-UI-550`) |
| Connector | anchor to anchor | `CreateConnector`, of the line kind armed, with an arrow cap at the end and a plain cap at the start (`TOILE-UI-456`), then the board selects the new arrow; a release on empty board emits nothing |
| Draw | press, move, release | one `CommitStroke` carrying the raw samples |
| Comment | click | none: the composer opens, and the thread is born with its first message (`features/ambre-spec-toile-comments.md`) |
| Laser | press, move, release | none: the point rides the presence sample and is never board state (`features/ambre-spec-toile-presence.md`) |
| Hand | drag | none: the camera moves (`features/ambre-spec-toile-viewport.md`) |

**Steps, on a gesture:**

1. the press arms a draft on the active tool, or hands the event to the Select machine;
2. each move updates the draft and repaints a local preview, and streams presence;
3. the release turns the draft into exactly one command (`TOILE-UI-008`);
4. a release that describes nothing -- a connector on empty board, a pen path of one node -- emits
   none. A shape under the drag floor is not one of them: it falls back to the tool's default size
   (`TOILE-UI-249`). A handle is one of them: a press that moved nothing emits no transform
   (`TOILE-UI-252`).

**The default sizes.** A click places a note of 120 by 120 px and a shape of 120 by 80 px. It places
a text of 200 by 40 px (`TOILE-UI-249`). A clicked frame takes the size of the last slide, which the
engine alone knows, so the command carries the click (`TOILE-UI-550`). A clicked line is level.

**The nine shapes.** They are the rectangle, the rounded rectangle, the ellipse, the triangle, the
diamond, the parallelogram, the cylinder, the hexagon and the line. The rounded one is a rectangle with
a corner of 16 px, and the plain one has none. A line is a box with no height, turned to join its two
ends, so it needs no stored direction (`TOILE-UI-554`).

**The live preview is local.** A move, resize or rotate feeds the in-flight geometry into the same
per-element override a presentation transition uses, so the object itself follows the drag. Nothing
is written while the pointer is down. The gesture costs no round trip and no history entry, and the
release still commits one undo item.

**A creation lands on a later frame.** The Logic thread mints the element, so the view holds no
element to paint or to hit-test until the answer drains. Until that frame, the view paints the draft
of the release in its place (`TOILE-UI-464`). It also holds the board input that comes in that
window and replays it in order once the frame lands (`TOILE-UI-465`). A refusal ends the wait, and so
does the bound of `ambre-spec-budgets.md` section 2. The input then goes to the board as it stands.

**A new text takes its letters at once.** Its editor opens on that same later frame. The press
already said where the text goes, so the view holds what is typed for the editor (`TOILE-UI-528`).
It holds it until the answer comes, past the wait of the board too. `Enter` and a double-click on a
shape or a note that exists follow the same rule.

A character key is left to the browser, which turns it into text. Held as a board key, it would arm
a tool on the replay, and the letter would be lost.

**A closed text gives the keys back at once.** The close waits for the next paint, which shapes the
last letters. What comes meanwhile is for the board, so it waits for that paint (`TOILE-UI-533`). A
second `Escape` in the same frame thus deselects the element.

**Cancelling.** `Escape` and a tool switch both drop the draft. `Escape` also re-arms Select, so an
abandoned creation tool stops placing elements on the next click (`TOILE-UI-009`).

**Code:**

* `crates/ambre-toile/src/ui/tool/machine.rs` -- the machine, the drafts and the previews;
* `ui/tool/drawn.rs` -- the box a drag of a shape or of a frame lands on;
* `ui/tool/select.rs` and `ui/tool/geometry.rs` -- the handles;
* `ui/palette.rs` -- the command ids, the chords, the cursors and the typing guard;
* `ui/view.rs` -- the pointer and key handlers, the space-drag and the tool signal.

---

## 3. SURFACE

**The palette.** One button per tool, each a registry command whose active state reflects the
machine (`ambre-spec-chrome.md`). The sticky button opens a swatch popover that arms the tool in the
picked colour and remembers it.

A tool sub-option that is not a per-element style is a palette
signal, folded into the command the tool emits. The connector routing is one. The Shapes button arms
the last shape used, and its arrow opens the nine (`CHROME-291`). The Arrow button does the same for
the three kinds of line (`TOILE-UI-558`).

**The chords.** One bare key per tool, bound in the launcher keymap and refused while the pointer
is in a text field (`TOILE-UI-040`). Over one selected element that takes a text, the letter is text
(`TOILE-UI-060`). The modes of the mockup take its letters, the frame takes F, and the three other
tools take B, M and L (`CHROME-292`).

**The cursor.** A note-shaped cursor arms the sticky tool, a crosshair the other creation tools, a
grab hand the Hand tool, an arrow Select. Over a single selection it also follows the hovered handle.
It shows the double arrow of the axis that side resizes along, tilted to the element's angle. The
rotate handle of a group shows a rotation cursor. An upright element takes the native keyword, a
rotated one a drawn cursor at the exact angle, because a native resize cursor cannot rotate
(`TOILE-UI-039`).

**The keyboard, on the canvas.**

| Shortcut | Effect |
|---|---|
| `Escape` | leaves a focused embed; otherwise one press does the rest at once: it cancels the gesture, re-arms Select, clears the selection and leaves the group scope (`TOILE-UI-009`, `TOILE-UI-257`, `TOILE-UI-239`) |
| `Space` held, with a drag | pans, in any tool, and the release gives the board back to it (`TOILE-UI-041`, `TOILE-UI-256`) |
| `Delete`, `Backspace` | deletes the selection (`TOILE-UI-545`) |
| arrow keys, with `Shift` or `Ctrl` | nudges the selection by one world unit, or ten; with the snap on, by one grid line, ten lines, or one unit (`TOILE-UI-426`) |
| `Ctrl/Cmd+Z`, `Ctrl/Cmd+Shift+Z`, `Ctrl/Cmd+Y` | undo and redo (`TOILE-UI-545`, `features/ambre-spec-toile-undo.md`) |
| `Ctrl/Cmd+D` | duplicates the selection at a small diagonal offset (`TOILE-UI-545`) |
| `Ctrl/Cmd+G`, `Ctrl/Cmd+Shift+G` | groups and ungroups (`TOILE-UI-545`, `features/ambre-spec-toile-groups.md`) |
| `Ctrl/Cmd+A` | selects the board (`TOILE-UI-545`, `features/ambre-spec-toile-selection.md`) |
| a printable character, on a single note or text element | enters the inline editor and replaces the body (`TOILE-UI-060`, `TOILE-UI-202`, `features/ambre-spec-toile-text-editing.md`) |

**After a placement.** A note or a text element opens its editor as soon as its id comes back. The
board returns to Select, ready to type into (`TOILE-UI-038`). A drawn shape or frame is selected, and
the board returns to Select (`TOILE-UI-549`, `TOILE-UI-555`). While a frame is dragged, its size stands
under the box.

---

## 4. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| One explicit machine owns every gesture | a handler per tool, each free to emit what it wants | every tool times press, move and release is a matrix, and spreading it over the features that own each element makes "one command per gesture" a rule nobody can check. One machine makes it a property of one module |
| Nothing is written while the pointer is down | streaming the transform as it moves | a drag at 60 frames a second is sixty operations, sixty history entries and sixty deltas for one user action. The presence path already streams it without touching the document |
| The preview transforms the object, not a box | drawing the selection box alone during the gesture | a user resizing a note wants to see the text reflow, and an outline says where it will land, not what it will look like |
| A degenerate gesture emits nothing | committing whatever the gesture described, however small | a click is how a user cancels, and a zero-area shape or a connector to nowhere is an element only an undo can remove. A transform handle is read the same way: a press that never moved commits nothing (`TOILE-UI-252`) |
| A click with a creation tool falls back to a default size | requiring a drag for every creation | placing a note is a click, not a drag, and sizing every note makes the fastest gesture on a whiteboard the slowest |
| The colour rides the sticky tool | arming a colour separately from the tool | a create-then-restyle is two operations, two undo items and a visible flash of the wrong colour |
| `Escape` re-arms Select | cancelling the gesture and keeping the tool | an armed creation tool is invisible once the popover closes, and a user who pressed `Escape` to abort does not expect the next click to place a note |
| The active tool never reaches the Logic thread | a tool register on the document | two users would fight over it. The tool decides what a pointer event means, and the Logic thread sees only the command that results |
| A line is a turned box with no height | a box whose diagonal the line follows | such a box draws two of the four directions, so the other two need a stored flip. A build that cannot read the flip draws the wrong line |

---

## 5. NOT BUILT, AND NOT YET RULED

* **The pen has no node editing.** A path is built across clicks and committed once. Dragging the
  nodes of a committed path is described and unbuilt, so a path is editable by its box alone.
* **The freehand refusal is unreachable.** Press and release each push a sample, so the guard that
  would drop a stroke of one point can never fire. A click with Draw armed commits a two-point
  stroke standing still.
* **A resize has no floor.** The rectangle is normalised and nothing bounds it. Dragging a handle
  past the opposite edge lands an element at zero width or height. The decision above says a
  degenerate gesture never reaches that case.
* **Nothing here states what a gesture does over a focused embed.** The rule that routes a press to
  the child rather than to the board is written on the embed side alone
  (`features/ambre-spec-toile-embeds.md section 4`).
