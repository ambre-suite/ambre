//! The cells an open formula reads, picked by the pointer and by the arrows.
//! Each test goes from the event the host sends to the text of the editor.

use super::*;
use crate::message::SheetTab;
use ambre_core::id::Sheet;

impl Rig {
    /// A view whose active cell is `E5` and whose editor holds `text`.
    fn formula(text: &str) -> Self {
        let mut rig = Self::new();
        rig.answer(tabs("home"));
        rig.press(4, 4, ModifierKeys::NONE);
        rig.release(4, 4);
        rig.frame();
        rig.type_text(text);
        rig.frame();
        rig.sent();
        rig
    }

    fn mid(&self, row: u32, col: u32) -> (f64, f64) {
        let cell = self.view.state.cell_pixel_rect(at(row, col));
        let mid = cell.expect("the cell is in view").center();
        (mid.x, mid.y)
    }

    /// The corner of the frame of the `nth` reference.
    fn corner(&self, nth: usize) -> (f64, f64) {
        let cells = self.view.state.formula_refs[nth].cells;
        let frame = self.view.state.range_pixel_rect(cells).expect("a frame");
        (frame.x1, frame.y1)
    }

    fn press_at(&mut self, at: (f64, f64), mods: Flags<ModifierKeys>) {
        let _ = self.view.handle_input(&InputEvent::PointerDown {
            at: pointer(at.0, at.1),
            button: PointerButton::Primary,
            mods,
        });
    }

    fn press(&mut self, row: u32, col: u32, mods: Flags<ModifierKeys>) {
        self.press_at(self.mid(row, col), mods);
    }

    fn move_to(&mut self, row: u32, col: u32) {
        let (x, y) = self.mid(row, col);
        let _ = self
            .view
            .handle_input(&InputEvent::PointerMove { at: pointer(x, y) });
    }

    fn release(&mut self, row: u32, col: u32) {
        let (x, y) = self.mid(row, col);
        let _ = self.view.handle_input(&InputEvent::PointerUp {
            at: pointer(x, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
    }

    /// The text of the open editor once a frame ran its edits.
    fn text(&mut self) -> Option<String> {
        self.frame();
        self.view.editor.as_ref().map(|ed| ed.text())
    }
}

/// The tabs `Home` and `Other two`, with `active` on screen while the first
/// session holds its cell.
fn tabs(active: &str) -> TrameEvent {
    let tab = |id: &str, name: &str| SheetTab {
        id: Id::<Sheet>::from_text(id.to_owned()),
        name: crate::message::SheetName::new(name).expect("a sheet name"),
    };
    TrameEvent::SheetList {
        sheets: vec![tab("home", "Home"), tab("other", "Other two")],
        hidden: Vec::new(),
        active: Id::<Sheet>::from_text(active.to_owned()),
        page: Default::default(),
        frozen: Default::default(),
        editing: Some(ambre_bus::Token::FIRST),
    }
}

/// `TRAME-UI-367`: a press writes the cell where a reference may stand, and
/// the next one replaces it. The selection of the grid does not move.
#[test]
fn a_press_writes_the_cell_where_a_reference_may_stand() {
    for open in ["=", "=SUM(", "=A9+", "=SUM(A9,"] {
        let mut rig = Rig::formula(open);
        let before = rig.view.state.active_cell();
        rig.press(1, 1, ModifierKeys::NONE);
        rig.release(1, 1);
        assert_eq!(rig.text(), Some(format!("{open}B2")));
        rig.press(2, 2, ModifierKeys::NONE);
        rig.release(2, 2);
        assert_eq!(rig.text(), Some(format!("{open}C3")));
        assert_eq!(rig.view.state.active_cell(), before);
        // A key typed after it follows it, and the next press adds a cell.
        rig.type_text("+");
        rig.press(0, 0, ModifierKeys::NONE);
        rig.release(0, 0);
        rig.frame();
        assert_eq!(rig.text(), Some(format!("{open}C3+A1")));
        assert_eq!(committed(&rig.sent()), None);
    }
}

/// `TRAME-UI-367`: a drag writes the range it sweeps, whichever way it goes,
/// and a press with Shift stretches the reference just picked.
#[test]
fn a_drag_writes_the_range_and_shift_stretches_it() {
    let mut rig = Rig::formula("=SUM(");
    rig.press(3, 2, ModifierKeys::NONE);
    rig.move_to(1, 1);
    assert_eq!(rig.text().as_deref(), Some("=SUM(B2:C4"));
    rig.release(1, 1);
    rig.press(5, 0, ModifierKeys::SHIFT);
    rig.release(5, 0);
    assert_eq!(rig.text().as_deref(), Some("=SUM(A4:C6"));
}

/// `TRAME-UI-367`: a press on a header writes the whole line.
#[test]
fn a_press_on_a_header_writes_the_whole_line() {
    let mut rig = Rig::formula("=SUM(");
    let (x, y) = (rig.mid(0, 1).0, rig.view.state.header_h().get() / 2.0);
    rig.press_at((x, y), ModifierKeys::NONE);
    assert_eq!(rig.text().as_deref(), Some("=SUM(B:B"));
    rig.release(0, 1);
    let (x, y) = (rig.view.state.header_w().get() / 2.0, rig.mid(2, 0).1);
    rig.press_at((x, y), ModifierKeys::NONE);
    assert_eq!(rig.text().as_deref(), Some("=SUM(3:3"));
}

/// `TRAME-UI-360`: where no reference may stand, the press ends the formula
/// and selects the cell.
#[test]
fn a_press_elsewhere_ends_the_formula() {
    let mut rig = Rig::formula("=A9");
    rig.press(1, 1, ModifierKeys::NONE);
    rig.release(1, 1);
    assert_eq!(rig.text(), None);
    assert_eq!(committed(&rig.sent()), Some("=A9"));
    assert_eq!(rig.view.state.active_cell(), at(1, 1));
}

/// `TRAME-UI-360`: a formula that does not read is finished as Enter finishes
/// it. The cell takes every letter typed, and opens on them again.
#[test]
fn a_press_finishes_a_formula_that_does_not_read_as_enter_does() {
    for typed in ["=A9)", "=SUM(A9", "=1 2"] {
        let mut entered = Rig::formula(typed);
        entered.key(Key::Enter);
        entered.frame();
        let mut pressed = Rig::formula(typed);
        pressed.press(1, 1, ModifierKeys::NONE);
        pressed.release(1, 1);
        pressed.frame();
        let sent = pressed.sent();
        assert_eq!(committed(&sent), Some(typed));
        assert_eq!(committed(&entered.sent()), Some(typed));
        assert_eq!(pressed.view.state.active_cell(), at(1, 1));
        assert_eq!(pressed.view.cell_seed(at(4, 4)), typed);
    }
}

/// `TRAME-UI-367`: a press right after a key, before any paint, reads the
/// formula with that key in it.
#[test]
fn a_press_before_the_paint_waits_for_the_typed_key() {
    let mut rig = Rig::formula("=A9");
    rig.type_text("*");
    rig.press(1, 1, ModifierKeys::NONE);
    rig.release(1, 1);
    rig.frame();
    assert_eq!(rig.text().as_deref(), Some("=A9*B2"));
    assert_eq!(committed(&rig.sent()), None);
}

/// `TRAME-UI-361`: on another sheet the formula stays open, its reference
/// names the sheet, and the commit shows its own sheet again.
#[test]
fn a_formula_stays_open_on_another_sheet_and_names_it() {
    let mut rig = Rig::formula("=A9+");
    rig.answer(tabs("other"));
    assert!(rig.view.is_editing(), "the formula stays open");
    rig.press(1, 1, ModifierKeys::NONE);
    rig.release(1, 1);
    assert_eq!(rig.text().as_deref(), Some("=A9+'Other two'!B2"));
    let framed: Vec<_> = rig
        .view
        .state
        .formula_refs
        .iter()
        .map(|r| r.cells)
        .collect();
    assert_eq!(framed, [CellRect::cell(at(1, 1))], "its own cells alone");
    rig.key(Key::Enter);
    rig.frame();
    let sent = rig.sent();
    assert_eq!(committed(&sent), Some("=A9+'Other two'!B2"));
    assert!(
        sent.iter().any(|c| matches!(
            c,
            TrameCommand::ActivateSheet { sheet_id } if sheet_id.as_str() == "home"
        )),
        "sent {sent:?}"
    );
    // The sheet on screen shows its own cell, not the formula of another.
    assert_eq!(rig.view.cell_seed(at(4, 4)), "");
}

/// `TRAME-UI-361`: a text that is no formula is written as the sheet changes.
#[test]
fn a_plain_text_is_written_when_the_sheet_changes() {
    let mut rig = Rig::formula("words");
    rig.answer(tabs("other"));
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("words"));
    assert!(!rig.view.is_editing());
}

/// `TRAME-UI-362`: a drag on the corner of a frame resizes its reference, and
/// one on its side moves it. Both keep the `$` marks.
#[test]
fn a_drag_on_a_frame_resizes_or_moves_its_reference() {
    let mut rig = Rig::formula("=SUM($B$2:C3)");
    rig.press_at(rig.corner(0), ModifierKeys::NONE);
    rig.move_to(5, 3);
    rig.release(5, 3);
    assert_eq!(rig.text().as_deref(), Some("=SUM($B$2:D6)"));

    let mut rig = Rig::formula("=SUM($B$2:C3)");
    let left = rig.view.state.cell_pixel_rect(at(1, 1)).expect("in view");
    rig.press_at((left.x0, left.center().y), ModifierKeys::NONE);
    rig.move_to(3, 2);
    rig.release(3, 2);
    let moved = rig.text().expect("the formula is open");
    assert!(moved.starts_with("=SUM($"), "{moved}");
    let cells = rig.view.state.formula_refs[0].cells;
    assert_eq!(cells.bottom_right.row.get() - cells.top_left.row.get(), 1);
    assert_eq!(cells.bottom_right.col.get() - cells.top_left.col.get(), 1);
    assert_eq!(cells.top_left.row, Pos::<Row>::new(3));
    assert_eq!(committed(&rig.sent()), None);
}

/// `TRAME-UI-363`: an arrow picks the cell beside the formula, the next one
/// moves on, and Shift stretches. `F2` gives the arrows back to the caret.
#[test]
fn an_arrow_picks_a_cell_where_a_reference_may_stand() {
    let mut rig = Rig::formula("=");
    rig.key(Key::ArrowUp);
    assert_eq!(rig.text().as_deref(), Some("=E4"));
    rig.key(Key::ArrowLeft);
    assert_eq!(rig.text().as_deref(), Some("=D4"));
    rig.chord(Key::ArrowUp, ModifierKeys::SHIFT);
    assert_eq!(rig.text().as_deref(), Some("=D3:D4"));
    rig.type_text("+");
    rig.key(Key::F(FunctionKey::F2));
    rig.key(Key::ArrowLeft);
    rig.type_text("9");
    assert_eq!(rig.text().as_deref(), Some("=D3:D49+"));
}

/// `TRAME-UI-364`: the `$` button turns the reference at the caret, as `F4`.
#[test]
fn the_anchor_button_turns_the_reference_at_the_caret() {
    let mut rig = Rig::formula("=A9");
    rig.view.formula.action = Some(FormulaAction::TurnAnchors);
    rig.frame();
    assert_eq!(rig.text().as_deref(), Some("=$A$9"));
}

/// `TRAME-UI-365`: the field of a formula grows to stay whole. In the last
/// column shown it grows to the left, and it never leaves the grid.
#[test]
fn the_field_of_a_formula_is_shown_whole() {
    let mut rig = Rig::new();
    let state = &rig.view.state;
    let last = (0..60)
        .take_while(|&col| state.cell_pixel_rect(at(0, col)).is_some())
        .last()
        .expect("a column in view");
    let cell = state.cell_pixel_rect(at(0, last)).expect("in view");
    rig.press_at((cell.x0 + 4.0, cell.center().y), ModifierKeys::NONE);
    rig.release(0, 0);
    rig.frame();
    rig.type_text("=SUM(A1:A20)+SUM(B1:B20)+SUM(C1:C20)");
    rig.frame();
    let field = rig.view.editor_field.expect("the field is drawn");
    let right = rig.view.state.canvas_width.get();
    assert!(field.x1 <= right + 0.01, "cut at the edge: {field:?}");
    assert!(field.x0 < cell.x0, "it grows to the left: {field:?}");
    assert!(field.x0 >= rig.view.state.header_w().get());
    // Past the whole width it wraps, though it holds no space.
    rig.type_text(&"+SUM(A1:A20)".repeat(20));
    rig.frame();
    let wrapped = rig.view.editor_field.expect("the field is drawn");
    assert!(wrapped.x0 < field.x0, "{wrapped:?}");
    assert!(wrapped.x1 <= right + 0.01, "cut at the edge: {wrapped:?}");
    assert!(wrapped.height() > field.height() * 1.5, "{wrapped:?}");
}

/// `TRAME-UI-366`: the grid frames the cells each reference reads, and two
/// that name the same cells share one colour.
#[test]
fn the_grid_frames_the_cells_a_formula_reads() {
    let mut rig = Rig::formula("=A1+B2+$A$1");
    let inks: Vec<_> = rig.view.state.formula_refs.iter().map(|r| r.ink).collect();
    assert_eq!(inks.len(), 3);
    assert_eq!(inks[0], inks[2]);
    assert_ne!(inks[0], inks[1]);
    assert_eq!(
        rig.view.live_edit(),
        crate::ui::completion::LiveEdit::Formula(crate::ui::completion::FormulaHelp::Nothing)
    );
    rig.key(Key::Escape);
    rig.frame();
    assert_eq!(
        rig.view.live_edit(),
        crate::ui::completion::LiveEdit::Closed
    );
    assert!(rig.view.state.formula_refs.is_empty());
}
