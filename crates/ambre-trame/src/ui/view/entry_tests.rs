//! What each key and each press of the grid does, from the event the host
//! sends to the command that leaves.

use super::*;
use crate::ui::grid::{AxisPos, HeaderHit};
use ambre_commands::SelectionMode;

impl Rig {
    /// Hold the primary button from `from` to `to`, and stay there.
    fn hold_from(&mut self, from: (f64, f64), to: (f64, f64)) {
        let _ = self.view.handle_input(&InputEvent::PointerDown {
            at: pointer(from.0, from.1),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
        self.hover(to);
    }

    /// Move the pointer to `to`.
    fn hover(&mut self, to: (f64, f64)) {
        let _ = self.view.handle_input(&InputEvent::PointerMove {
            at: pointer(to.0, to.1),
        });
    }

    /// Let the primary button go at `at`.
    fn let_go(&mut self, at: (f64, f64)) {
        let _ = self.view.handle_input(&InputEvent::PointerUp {
            at: pointer(at.0, at.1),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
    }

    fn double_click(&mut self, at: (f64, f64)) {
        let _ = self.view.handle_input(&InputEvent::DoubleClick {
            at: pointer(at.0, at.1),
        });
    }

    fn handle_mid(&self) -> (f64, f64) {
        let mid = self
            .view
            .state
            .fill_handle_rect()
            .expect("a handle")
            .center();
        (mid.x, mid.y)
    }

    /// The point of the header strip that sizes column `col`.
    fn col_boundary(&self, col: u32) -> (f64, f64) {
        (self.col_edge(col), self.view.state.header_h().get() * 0.8)
    }

    /// The point of the header strip that sizes row `row`.
    fn row_boundary(&self, row: u32) -> (f64, f64) {
        let row = Pos::<Row>::new(row);
        let state = &self.view.state;
        (
            state.header_w().get() * 0.8,
            state.row_y(row).get() + state.row_height_of(row).get(),
        )
    }
}

/// `TRAME-UI-296`: the pointer shows the drag it would start, over the fill
/// handle and over a boundary of each strip, and nothing over a cell.
#[test]
fn the_cursor_names_the_drag_a_press_would_start() {
    let mut rig = Rig::new();
    rig.frame();
    for (at, cursor) in [
        (rig.handle_mid(), GridCursor::Crosshair),
        (rig.col_boundary(1), GridCursor::ColResize),
        (rig.row_boundary(2), GridCursor::RowResize),
        (rig.cell_mid(5, 3), GridCursor::Unset),
    ] {
        rig.hover(at);
        assert_eq!(rig.view.hover_cursor, cursor, "at {at:?}");
    }
    // The upper half of the same boundary offers the insert.
    rig.hover((rig.col_edge(1), 2.0));
    assert_eq!(
        rig.view.state.insert_hint,
        Some(HeaderHit::ColInsert(Pos::<Col>::new(2)))
    );
}

/// `TRAME-UI-134`: a drag of the handle asks for every cell from the source
/// to its edge, along one axis, and selects what it fills.
#[test]
fn a_drag_of_the_handle_fills_to_its_edge() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    let to = rig.cell_mid(4, 1);
    rig.hold_from(rig.handle_mid(), to);
    assert_eq!(rig.view.state.fill_preview, Some(rect(0, 0, 4, 0)));
    rig.let_go(to);
    let sent = rig.sent();
    assert!(
        sent.iter().any(|c| matches!(
            c,
            TrameCommand::FillRange { src, dest, .. }
                if *src == rect(0, 0, 0, 0) && *dest == rect(0, 0, 4, 0)
        )),
        "sent {sent:?}"
    );
    assert_eq!(
        rig.view.state.selection.selected().every_cell(),
        rect(0, 0, 4, 0)
    );
}

/// `TRAME-UI-156`: a double-click on a cell opens the editor on its formula,
/// as `F2` does.
#[test]
fn a_double_click_opens_the_editor_on_the_formula() {
    let mut rig = Rig::new();
    rig.store((2, 1), "=1+1", "2");
    rig.frame();
    rig.double_click(rig.cell_mid(2, 1));
    rig.frame();
    assert_eq!(rig.active(), (2, 1));
    assert!(rig.view.editor.is_some());
    assert_eq!(rig.view.formula.text, "=1+1");
}

/// `TRAME-UI-159`: each editing key of an open session edits the text or
/// moves its caret. The probe letter shows where the caret stands.
#[test]
fn each_editing_key_acts_on_the_text_alone() {
    const CASES: &[(&[Key], &str)] = &[
        (&[Key::ArrowLeft], "abXc"),
        (&[Key::Home], "Xabc"),
        (&[Key::Home, Key::ArrowRight], "aXbc"),
        (&[Key::Home, Key::End], "abcX"),
        (&[Key::Backspace], "abX"),
        (&[Key::Home, Key::Delete], "Xbc"),
        // One line: the caret has no line above or below to reach.
        (&[Key::ArrowUp, Key::End], "abcX"),
        (&[Key::ArrowDown], "abcX"),
    ];
    for (keys, expected) in CASES {
        let mut rig = Rig::new();
        rig.store((1, 1), "abc", "abc");
        rig.frame();
        rig.double_click(rig.cell_mid(1, 1));
        rig.frame();
        rig.sent();
        for key in *keys {
            assert!(rig.key(*key), "{key:?} is consumed");
            rig.frame();
        }
        assert_eq!(rig.active(), (1, 1), "{keys:?} moved the grid");
        rig.type_text("X");
        rig.key(Key::Enter);
        rig.frame();
        assert_eq!(committed(&rig.sent()), Some(*expected), "after {keys:?}");
    }
    // Shift with a caret key selects the text it crosses.
    let mut rig = Rig::new();
    rig.store((0, 0), "abc", "abc");
    rig.frame();
    rig.key(Key::F(FunctionKey::F2));
    rig.chord(Key::ArrowLeft, ModifierKeys::SHIFT);
    rig.type_text("X");
    rig.key(Key::Enter);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("abX"));
}

/// `TRAME-UI-297`: `Ctrl+A` in an open session selects its text, so the next
/// letter replaces it. The grid keeps its selection.
#[test]
fn select_all_in_a_session_takes_the_text_alone() {
    let mut rig = Rig::new();
    rig.store((1, 1), "abc", "abc");
    rig.frame();
    rig.double_click(rig.cell_mid(1, 1));
    rig.frame();
    rig.sent();
    assert!(rig.chord(Key::Char(KeyChar::A), ModifierKeys::PRIMARY));
    rig.frame();
    assert_eq!(rig.view.state.selection, Selection::single(at(1, 1)));
    rig.type_text("X");
    rig.key(Key::Enter);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("X"));
}

/// A sheet of the Logic thread with a text in each cell of `cells`.
fn sheet_of(cells: &[(u32, u32)]) -> crate::logic::TrameState {
    let mut logic = crate::logic::TrameState::new();
    for (row, col) in cells {
        logic.enter_text(Pos::new(*row), Pos::new(*col), "x".to_owned());
    }
    logic
}

/// Hand `logic` what the view asked and where its cursor is, and the view the
/// answer.
fn hear_the_end(rig: &mut Rig, logic: &mut crate::logic::TrameState) {
    for command in rig.sent() {
        if matches!(command, TrameCommand::SetActiveCell { .. }) {
            logic.handle_command(command);
        } else if matches!(command, TrameCommand::RequestContentEnd { .. }) {
            for event in logic.handle_command(command).display {
                rig.answer(event);
            }
        }
    }
}

/// `TRAME-UI-389`: the answer to a jump moves nothing once the cursor went
/// elsewhere, or once a text is under edit.
#[test]
fn a_late_jump_leaves_the_cursor_where_the_user_put_it() {
    for typed in [None, Some("a")] {
        let mut rig = Rig::new();
        let mut logic = sheet_of(&[(1000, 1)]);
        rig.frame();
        let (x, y) = rig.cell_mid(3, 2);
        rig.click(x, y);
        rig.chord(Key::End, ModifierKeys::PRIMARY);
        let lands = match typed {
            Some(text) => {
                rig.type_text(text);
                (3, 2)
            }
            None => {
                rig.chord(Key::ArrowDown, ModifierKeys::NONE);
                (4, 2)
            }
        };
        hear_the_end(&mut rig, &mut logic);
        assert_eq!(rig.active(), lands, "typed {typed:?}");
        assert_eq!(rig.view.editor.is_some(), typed.is_some());
    }
}

/// `TRAME-UI-298`: the keys that jump over the grid with no session open.
#[test]
fn each_jump_key_lands_where_the_table_says() {
    const NONE: Flags<ModifierKeys> = ModifierKeys::NONE;
    const JUMP: Flags<ModifierKeys> = ModifierKeys::PRIMARY;
    const SHIFT: Flags<ModifierKeys> = ModifierKeys::SHIFT;
    let page = {
        let mut rig = Rig::new();
        rig.frame();
        rig.view.state.viewport_rows.get()
    };
    for (key, mods, lands) in [
        (Key::Enter, NONE, (4, 2)),
        (Key::Enter, SHIFT, (2, 2)),
        (Key::Tab, NONE, (3, 3)),
        (Key::Tab, SHIFT, (3, 1)),
        (Key::PageDown, NONE, (3 + page, 2)),
        (Key::PageUp, NONE, (0, 2)),
        (Key::Home, NONE, (3, 0)),
        (Key::Home, JUMP, (0, 0)),
        (Key::End, NONE, (3, 5)),
        (Key::End, JUMP, (1000, 1)),
    ] {
        let mut rig = Rig::new();
        // The page holds no cell of the sheet: the last row is far below.
        let mut logic = sheet_of(&[(3, 5), (1000, 1)]);
        rig.frame();
        let (x, y) = rig.cell_mid(3, 2);
        rig.click(x, y);
        assert!(rig.chord(key, mods), "{key:?} is consumed");
        hear_the_end(&mut rig, &mut logic);
        assert_eq!(rig.active(), lands, "{key:?} with {mods:?}");
        assert!(!rig.view.state.selection.is_multi(), "{key:?} extended");
    }
}

/// `TRAME-UI-397`, `TRAME-UI-398`: `Ctrl` with an arrow, and with `Shift`,
/// from the key and from the command of the palette.
#[test]
fn ctrl_and_an_arrow_go_to_the_edge_of_the_block() {
    use crate::ui::block_jumps::BLOCK_JUMPS;
    let keys = [
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
    ];
    let lands = [(1, 2), (400, 2), (3, 0), (3, 5)];
    for ((place, (id, _, mode)), pressed) in BLOCK_JUMPS
        .into_iter()
        .enumerate()
        .flat_map(|jump| [(jump, true), (jump, false)])
    {
        let mut rig = Rig::new();
        let mut logic = sheet_of(&[(1, 2), (3, 0), (3, 5), (400, 2)]);
        rig.frame();
        let (x, y) = rig.cell_mid(3, 2);
        rig.click(x, y);
        if pressed {
            let mods = match mode {
                SelectionMode::Move => ModifierKeys::PRIMARY,
                SelectionMode::Extend => ModifierKeys::PRIMARY_SHIFT,
            };
            assert!(rig.chord(keys[place % 4], mods), "{id:?} is consumed");
        } else {
            rig.view.run_view_command(id);
        }
        hear_the_end(&mut rig, &mut logic);
        let to = lands[place % 4];
        let selection = &rig.view.state.selection;
        match mode {
            SelectionMode::Move => {
                assert_eq!(rig.active(), to, "{id:?}");
                assert!(!selection.is_multi(), "{id:?} extended");
            }
            SelectionMode::Extend => {
                assert_eq!(rig.active(), (3, 2), "{id:?}");
                assert_eq!(selection.corner, at(to.0, to.1), "{id:?}");
            }
        }
    }
}

/// `TRAME-UI-399`: `Ctrl` with an arrow in an open editor moves the caret, and
/// the cell stays under edit.
#[test]
fn ctrl_and_an_arrow_stay_in_an_open_editor() {
    let mut rig = Rig::new();
    let mut logic = sheet_of(&[(400, 2)]);
    rig.frame();
    let (x, y) = rig.cell_mid(3, 2);
    rig.click(x, y);
    rig.type_text("one two");
    rig.frame();
    for key in [Key::ArrowLeft, Key::ArrowDown] {
        rig.chord(key, ModifierKeys::PRIMARY);
        rig.frame();
    }
    let asked = rig
        .sent()
        .iter()
        .any(|command| matches!(command, TrameCommand::RequestContentEnd { .. }));
    assert!(!asked, "a jump was asked under an open editor");
    hear_the_end(&mut rig, &mut logic);
    assert!(rig.view.editor.is_some());
    assert_eq!(rig.active(), (3, 2));
}

/// `TRAME-UI-030`: Shift with a navigation key moves the far corner alone.
/// Shift with a press on a header does it on a band.
#[test]
fn shift_extends_from_the_keys_and_from_a_header() {
    let mut rig = Rig::new();
    let mut logic = sheet_of(&[(3, 4)]);
    rig.frame();
    for (key, reached) in [
        (Key::ArrowDown, rect(3, 2, 4, 2)),
        (Key::ArrowRight, rect(3, 2, 3, 3)),
        (Key::Home, rect(3, 0, 3, 2)),
        (Key::End, rect(3, 2, 3, 4)),
    ] {
        let (x, y) = rig.cell_mid(3, 2);
        rig.click(x, y);
        rig.chord(key, ModifierKeys::SHIFT);
        hear_the_end(&mut rig, &mut logic);
        assert_eq!(rig.active(), (3, 2), "{key:?}");
        assert_eq!(
            rig.view.state.selection.selected().every_cell(),
            reached,
            "{key:?}"
        );
    }
    let (x, y) = rig.col_header_mid(1);
    rig.click(x, y);
    let (x, y) = rig.col_header_mid(3);
    rig.shift_click(x, y);
    assert_eq!(
        rig.view.state.selection,
        Selection::axis(AxisPos::Col(COL_1), AxisPos::Col(Pos::<Col>::new(3)))
    );
}

/// `TRAME-UI-032`: `Delete` and `Backspace` clear the selected rectangle in
/// one command. `Shift+Delete` is left to the host, which serves the cut.
#[test]
fn a_clear_reaches_each_selected_cell_in_one_command() {
    for key in [Key::Delete, Key::Backspace] {
        let mut rig = Rig::new();
        rig.frame();
        rig.select_range((0, 0), (1, 1));
        rig.sent();
        assert!(!rig.chord(Key::Delete, ModifierKeys::SHIFT));
        assert!(rig.sent().is_empty(), "the cut belongs to the host");
        assert!(rig.key(key));
        let sent = rig.sent();
        let [TrameCommand::SetCellsBatch { cells }, ..] = sent.as_slice() else {
            panic!("{key:?} sent {sent:?}");
        };
        let mut cleared: Vec<CellPos> = cells.iter().map(|(at, _)| *at).collect();
        cleared.sort_unstable();
        assert_eq!(cleared, [at(0, 0), at(0, 1), at(1, 0), at(1, 1)]);
        assert!(cells.iter().all(|(_, text)| text.is_empty()));
    }
}

/// `TRAME-UI-033`: a press on a header, a sweep along the strip and a press
/// on the corner each take whole lines. None asks how high the sheet is.
#[test]
fn a_press_on_a_header_takes_whole_lines() {
    let mut rig = Rig::new();
    rig.frame();
    let col = |c: u32| AxisPos::Col(Pos::<Col>::new(c));
    let row = |r: u32| AxisPos::Row(Pos::<Row>::new(r));
    for (from, to, band) in [
        (
            rig.col_header_mid(2),
            rig.col_header_mid(2),
            (col(2), col(2)),
        ),
        (
            rig.col_header_mid(4),
            rig.col_header_mid(6),
            (col(4), col(6)),
        ),
        (
            rig.row_header_mid(1),
            rig.row_header_mid(3),
            (row(1), row(3)),
        ),
        (
            rig.corner_mid(),
            rig.corner_mid(),
            (col(0), AxisPos::Col(crate::LAST_COL)),
        ),
    ] {
        rig.hold_from(from, to);
        rig.let_go(to);
        assert_eq!(rig.view.state.selection, Selection::axis(band.0, band.1));
        assert!(rig.view.axis_drag.is_none(), "the sweep ended");
    }
}

/// `TRAME-UI-299`: a press on a selected header grabs its line, and the drag
/// marks the boundary the line would land at. A release on its own place
/// sends nothing.
#[test]
fn a_selected_header_is_grabbed_and_marks_where_it_would_land() {
    let mut rig = Rig::new();
    rig.frame();
    let cases = [
        (rig.col_header_mid(1), rig.col_header_mid(3)),
        (rig.row_header_mid(1), rig.row_header_mid(3)),
    ];
    for (from, to) in cases {
        rig.click(from.0, from.1);
        let band = rig.view.state.selection.clone();
        rig.sent();
        // Its own place: a guide shows, and the release sends nothing.
        rig.hold_from(from, from);
        assert!(rig.view.state.reorder_preview.is_some(), "a guide");
        assert_eq!(rig.view.state.selection, band, "the band stays");
        rig.let_go(from);
        assert!(rig.sent().is_empty(), "a line dropped in place moved");
        // Another place: the guide follows, and the release moves the line.
        rig.hold_from(from, to);
        let guide = rig.view.state.reorder_preview.expect("a guide");
        assert!(
            matches!(
                guide,
                AxisPos::Col(c) if c.get() >= 3
            ) || matches!(guide, AxisPos::Row(r) if r.get() >= 3),
            "{guide:?}"
        );
        rig.let_go(to);
        let sent = rig.sent();
        assert!(
            matches!(
                sent.first(),
                Some(
                    TrameCommand::MoveColumn { from: COL_1, .. }
                        | TrameCommand::MoveRow { from: ROW_1, .. }
                )
            ),
            "sent {sent:?}"
        );
        assert_eq!(rig.view.state.reorder_preview, None);
    }
}

/// `TRAME-UI-044`: a drag that starts on the body of a header sizes nothing.
/// The boundary beside it does, on each strip.
#[test]
fn a_drag_sizes_a_line_from_its_boundary_alone() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    let resized = |sent: &[TrameCommand]| {
        sent.iter().any(|c| {
            matches!(
                c,
                TrameCommand::ResizeCol { .. } | TrameCommand::ResizeRow { .. }
            )
        })
    };
    let (col, row) = (rig.col_boundary(1), rig.row_boundary(1));
    for (from, sizes) in [
        (rig.col_header_mid(5), false),
        (rig.row_header_mid(5), false),
        (col, true),
        (row, true),
    ] {
        let to = (from.0 + 30.0, from.1 + 30.0);
        rig.hold_from(from, to);
        rig.let_go(to);
        let sent = rig.sent();
        assert_eq!(resized(&sent), sizes, "from {from:?}: {sent:?}");
    }
}

/// `TRAME-UI-300`: the boundary of a line inside a band sizes each line of
/// the band, and no other.
#[test]
fn a_boundary_inside_a_band_sizes_each_line_of_it() {
    let mut rig = Rig::new();
    rig.frame();
    let (from, to) = (rig.col_header_mid(1), rig.col_header_mid(3));
    rig.hold_from(from, to);
    rig.let_go(to);
    rig.sent();
    let from = rig.col_boundary(2);
    let to = (from.0 + 40.0, from.1);
    rig.hold_from(from, to);
    rig.let_go(to);
    let sized: Vec<(u32, f32)> = rig
        .sent()
        .iter()
        .filter_map(|c| match c {
            TrameCommand::ResizeCol { col, width, .. } => Some((col.get(), width.get())),
            _ => None,
        })
        .collect();
    let width = crate::ui::grid::COL_WIDTH.get() + 40.0;
    assert_eq!(sized, [(1, width), (2, width), (3, width)]);
}

/// `TRAME-UI-042`: a double-click on the boundary of a column with no text
/// gives it the default width back.
#[test]
fn a_double_click_gives_an_empty_column_its_default_width() {
    let mut rig = Rig::new();
    rig.frame();
    rig.drag_col_1_to(300.0);
    rig.double_click(rig.col_boundary(1));
    rig.frame();
    rig.sent();
    rig.answer(TrameEvent::ColumnContent {
        col: COL_1,
        cells: Vec::new(),
    });
    let sent = rig.sent();
    assert!(
        matches!(
            sent.as_slice(),
            [TrameCommand::ResizeCol { col: COL_1, width, .. }]
                if *width == crate::ui::grid::COL_WIDTH
        ),
        "sent {sent:?}"
    );
}

/// `TRAME-UI-301`: Escape with no session open drops the outline of the copied
/// range and the pending cut. The paste after it clears nothing.
#[test]
fn escape_drops_the_outline_and_the_pending_cut() {
    let mut rig = Rig::new();
    rig.store((0, 0), "a", "a");
    rig.frame();
    let (x, y) = rig.cell_mid(0, 0);
    rig.click(x, y);
    rig.view.clipboard_write(ClipboardWrite::Cut);
    assert_eq!(rig.view.state.clipboard_anchor, Some(rect(0, 0, 0, 0)));
    assert!(rig.key(Key::Escape));
    assert_eq!(rig.view.state.clipboard_anchor, None);
    assert!(!rig.key(Key::Escape), "a second Escape is not the grid's");
    let (x, y) = rig.cell_mid(5, 0);
    rig.click(x, y);
    rig.sent();
    rig.view.paste_clipboard(clip(0, "a"), PasteSource::Foreign);
    let sent = rig.sent();
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, TrameCommand::SetCellsBatch { .. })),
        "the paste cleared the source: {sent:?}"
    );
}

/// `KINETIC-002`: a flick of two fingers on the touchpad carries the grid on
/// once its samples stop.
#[test]
fn a_flick_of_the_touchpad_carries_the_grid_on() {
    let mut rig = Rig::new();
    rig.frame();
    for step in 0..5 {
        rig.clock.set(f64::from(step) * 16.0);
        rig.wheel(20.0, 0, ModifierKeys::NONE);
        rig.frame();
    }
    let paused = rig.top();
    for step in 8..60 {
        rig.clock.set(f64::from(step) * 16.0);
        rig.frame();
    }
    assert!(rig.top() > paused, "the glide died at {paused}");
}

/// `KINETIC-003` and `KINETIC-004`: a finger drags the grid by whole cells and
/// a flick carries it on. A finger that barely moves is a click.
#[test]
fn a_finger_drags_the_grid_and_a_tap_selects() {
    let mut rig = Rig::new();
    rig.frame();
    let now = |ms: u32| Instant::<PageLoad>::new(f64::from(ms));
    let (x, y) = rig.cell_mid(12, 1);
    rig.view.touch_down(pointer(x, y), now(0));
    for step in 1..=6_u32 {
        let up = f64::from(step) * 20.0;
        rig.view.touch_move(pointer(x, y - up), now(step * 16));
    }
    let dragged = rig.top();
    assert!(dragged >= 3, "120 pixels are four rows, not {dragged}");
    assert_eq!(rig.active(), (0, 0), "a drag selects nothing");
    rig.view.touch_up(now(100));
    for step in 7..60 {
        rig.clock.set(f64::from(step) * 16.0);
        rig.frame();
    }
    assert!(rig.top() > dragged, "the flick died at once");

    let mut rig = Rig::new();
    rig.frame();
    let (x, y) = rig.cell_mid(4, 2);
    rig.view.touch_down(pointer(x, y), now(0));
    rig.view.touch_move(pointer(x + 1.0, y + 1.0), now(16));
    rig.view.touch_up(now(32));
    assert_eq!(rig.active(), (4, 2));
}

/// `TRAME-UI-274`: a jump, a step and a page each bring their cell whole on
/// screen, over lines of the default size and over wide columns.
#[test]
fn a_key_brings_its_cell_whole_on_screen() {
    let shown = |rig: &Rig| {
        let state = &rig.view.state;
        let cell = state.cell_pixel_rect(state.active_cell());
        cell.is_some_and(|r| r.y1 <= state.canvas_height.get() && r.x1 <= state.canvas_width.get())
    };
    let mut rig = Rig::new();
    rig.frame();
    for (key, times) in [
        (Key::ArrowDown, 40),
        (Key::ArrowRight, 20),
        (Key::PageDown, 3),
    ] {
        for step in 0..times {
            rig.key(key);
            rig.frame();
            assert!(shown(&rig), "{key:?} {step} left {:?} cut", rig.active());
        }
    }
    rig.chord(Key::Home, ModifierKeys::PRIMARY);
    rig.frame();
    assert!(rig.top() == 0 && shown(&rig));
    // Each column takes a third of the canvas.
    for col in 0..8 {
        rig.view.state.col_widths.insert(
            Pos::<Col>::new(col),
            ambre_core::Px::<ambre_core::Doc>::new(400.0),
        );
    }
    for step in 0..7 {
        rig.key(Key::ArrowRight);
        rig.frame();
        assert!(
            shown(&rig),
            "step {step} left {:?} off screen",
            rig.active()
        );
    }
}
