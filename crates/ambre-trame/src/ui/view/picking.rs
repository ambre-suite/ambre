//! TrameView: the cells a formula reads, picked on the grid while it is open
//! (`trame-cell-editing`).
//!
//! A press, a drag or an arrow writes a reference where one may stand. A drag
//! on the frame of a reference moves it, and one on its corner resizes it.

use super::*;
use ambre_canvas::PointerButton;
use ambre_commands::{Key, ModifierKeys};
use ambre_core::index::{Delta, Pos, Span};
use ambre_core::text_offset::Byte;
use ambre_core::{Flags, Point, Px, View};
use ambre_draw::Consumed;

use crate::ui::formula_refs::{Marks, SheetShown, ShownRef, sheet_prefix, shown_refs, spell};

/// How far from its frame a press still takes a reference.
const FRAME_REACH: f64 = 3.0;
/// How far from its corner a press still resizes a reference.
const CORNER_REACH: f64 = 7.0;
/// The same for a finger, which covers what it aims at.
const FINGER_REACH: f64 = 20.0;

/// The reference a gesture writes, while the caret stays after it.
#[derive(Clone, Debug)]
pub(crate) struct Pick {
    /// The bytes of the formula it covers.
    span: Span<Byte>,
    /// The sheet prefix it opens on.
    sheet: String,
    marks: Marks,
    /// The cell the gesture started on, which stays a corner.
    from: CellPos,
    /// The cell it points at.
    lead: CellPos,
    lines: Lines,
    held: Option<Hold>,
}

/// What a pick takes: cells, or whole lines from a header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lines {
    Cells,
    Cols,
    Rows,
}

/// The pointer drag that writes a pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hold {
    /// It sweeps the cells from the pressed one.
    Sweep,
    /// It carries the frame: the cell it took it by, and the cells it had.
    Carry { by: CellPos, cells: CellRect },
}

/// The part of a frame a point is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FramePart {
    Side,
    Corner,
}

impl TrameView {
    /// Whether the grid shows another sheet than the one the open session
    /// writes on (`TRAME-UI-361`).
    pub(crate) fn editor_is_away(&self) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|ed| ed.sheet != self.state.active_sheet)
    }

    /// The bytes of the open formula the caret or the selection holds, or
    /// `None` for another text and during a composition. The bar owns the
    /// caret while it holds the focus.
    pub(super) fn held_text(&self) -> Option<(String, Span<Byte>)> {
        let editor = self.editor.as_ref()?;
        let text = editor.text();
        if !text.starts_with('=') || editor.composition().is_some() {
            return None;
        }
        let held = if self.formula.focused == BarFocus::Focused {
            self.formula.held?
        } else {
            editor
                .selection()
                .or_else(|| editor.caret().map(|at| Span::new(at, at)))?
        };
        Some((text, held))
    }

    /// Whether `ev` must wait for the paint flush, which writes the typed keys
    /// into the buffer. A press or an arrow reads the formula, so it waits
    /// for the keys before it (`TRAME-UI-367`).
    pub(super) fn waits_for_text(&self, ev: &InputEvent) -> bool {
        let Some(editor) = self.editor.as_ref() else {
            return false;
        };
        if !self.deferred_input.is_empty() {
            return match ev {
                InputEvent::Wheel { .. } => false,
                InputEvent::PointerDown { .. }
                | InputEvent::PointerMove { .. }
                | InputEvent::PointerUp { .. }
                | InputEvent::DoubleClick { .. } => true,
                _ => super::frame::waits_for_commit(ev),
            };
        }
        let asks = match ev {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                at,
                ..
            } => !self.pointer_in_editor(*at),
            InputEvent::Key { key, mods } => {
                // The keys of the list act on the name as it reads.
                let lists = matches!(key, Key::Tab | Key::Escape | Key::ArrowUp | Key::ArrowDown)
                    && (self.edit_mode == EditMode::Formula || editor.text().starts_with('='));
                !mods.contains(ModifierKeys::PRIMARY)
                    && (lists || self.edit_mode == EditMode::Formula && arrow(*key).is_some())
            }
            _ => false,
        };
        asks && self.pick.is_none() && editor.queued()
    }

    /// Answer `ev` for the references of the open formula, or `None` when it
    /// is the editor's.
    pub(super) fn handle_pick(&mut self, ev: &InputEvent) -> Option<Consumed> {
        if self.pick.as_ref().is_some_and(|p| p.held.is_some()) {
            return self.drag_pick(ev);
        }
        match ev {
            InputEvent::PointerDown {
                at,
                button: PointerButton::Primary,
                mods,
            } => self
                .press_pick(*at, *mods, CORNER_REACH)
                .then_some(Consumed::Yes),
            InputEvent::PointerMove { at } if !self.editor_text_drag => {
                self.hover_pick(*at);
                None
            }
            InputEvent::Key { key, mods }
                if self.edit_mode == EditMode::Formula
                    && !mods.contains(ModifierKeys::PRIMARY)
                    && !mods.contains(ModifierKeys::ALT) =>
            {
                let (rows, cols) = arrow(*key)?;
                self.step_pick(rows, cols, *mods).then_some(Consumed::Yes)
            }
            _ => None,
        }
    }

    /// A finger on the corner of a reference takes it, and any other one
    /// scrolls the sheet (`TRAME-UI-362`).
    pub(super) fn hold_reference(&mut self, at: Point<Px<View>>) -> Consumed {
        let on_corner = !self.pointer_in_editor(at)
            && self
                .frame_at(at, FINGER_REACH)
                .is_some_and(|(_, part)| part == FramePart::Corner);
        if on_corner && self.press_pick(at, ModifierKeys::NONE, FINGER_REACH) {
            Consumed::Yes
        } else {
            Consumed::No
        }
    }

    /// Whether a drag writes a reference.
    pub(super) fn drags_a_reference(&self) -> bool {
        self.pick.as_ref().is_some_and(|p| p.held.is_some())
    }

    /// Take a press on the grid for the formula. `false` leaves it to the
    /// editor, which ends the formula on a press elsewhere (`TRAME-UI-360`).
    fn press_pick(&mut self, at: Point<Px<View>>, mods: Flags<ModifierKeys>, corner: f64) -> bool {
        if self.pointer_in_editor(at) {
            return false;
        }
        let Some((text, held)) = self.held_text() else {
            return false;
        };
        if let Some((found, part)) = self.frame_at(at, corner) {
            let by = self.state.drag_cell_at(at);
            let (from, lead) = (found.cells.top_left, found.cells.bottom_right);
            self.pick = Some(Pick {
                span: found.span,
                sheet: found.sheet,
                marks: found.marks,
                from,
                lead,
                lines: Lines::Cells,
                held: Some(match (part, by) {
                    (FramePart::Side, Some(by)) => Hold::Carry {
                        by,
                        cells: found.cells,
                    },
                    _ => Hold::Sweep,
                }),
            });
            self.take_focus_from_the_bar();
            self.drag_point = Some(at);
            return true;
        }
        let Some((cell, lines)) = self.pointed(at) else {
            return false;
        };
        if let Some(pick) = self.pick.as_mut() {
            // Another press replaces the reference just picked, and one with
            // Shift stretches it.
            if !mods.contains(ModifierKeys::SHIFT) {
                pick.from = cell;
            }
            pick.lines = lines;
            pick.held = Some(Hold::Sweep);
        } else {
            let Some(span) = ambre_xlsx::formula::reference_place(&text, held) else {
                return false;
            };
            self.start_pick(span, cell, lines, Some(Hold::Sweep));
        }
        self.drag_point = Some(at);
        self.write_pick(cell);
        true
    }

    /// Open a pick over the bytes `span`, on the sheet the grid shows.
    fn start_pick(&mut self, span: Span<Byte>, at: CellPos, lines: Lines, held: Option<Hold>) {
        let sheet = if self.editor_is_away() {
            sheet_prefix(self.state.shown_sheet_name())
        } else {
            String::new()
        };
        self.pick = Some(Pick {
            span,
            sheet,
            marks: Marks::default(),
            from: at,
            lead: at,
            lines,
            held,
        });
        self.take_focus_from_the_bar();
    }

    /// The cell takes the edit over from the bar: the caret goes after the
    /// reference, and the next key follows it.
    fn take_focus_from_the_bar(&mut self) {
        if self.formula.focused == BarFocus::Focused {
            self.text_input.clear();
            self.formula.focused = BarFocus::Blurred;
        }
        self.text_input.focus();
    }

    /// What a press at `at` names: a cell, or the line of a header.
    fn pointed(&self, at: Point<Px<View>>) -> Option<(CellPos, Lines)> {
        if let Some(cell) = self.state.cell_at(at) {
            return Some((self.state.snap_to_master(cell), Lines::Cells));
        }
        let (col, row) = (self.state.col_at_x(at.x), self.state.row_at_y(at.y));
        match (col, row) {
            (Some(col), None) => Some((CellPos::new(Pos::ZERO, col), Lines::Cols)),
            (None, Some(row)) => Some((CellPos::new(row, Pos::ZERO), Lines::Rows)),
            _ => None,
        }
    }

    /// Point the pick at `lead`, and write its reference over the last one.
    fn write_pick(&mut self, lead: CellPos) {
        let Some(pick) = self.pick.as_mut() else {
            return;
        };
        pick.lead = lead;
        let cells = CellRect::spanning(pick.from, lead);
        let cells = match pick.lines {
            Lines::Cells if cells.is_single_cell() => cells,
            Lines::Cells => self.state.expand_to_merges(cells),
            Lines::Cols => CellRect::spanning(
                CellPos::new(Pos::ZERO, cells.top_left.col),
                CellPos::new(crate::LAST_ROW, cells.bottom_right.col),
            ),
            Lines::Rows => CellRect::spanning(
                CellPos::new(cells.top_left.row, Pos::ZERO),
                CellPos::new(cells.bottom_right.row, crate::LAST_COL),
            ),
        };
        let text = format!("{}{}", pick.sheet, spell(cells, pick.marks));
        let span = pick.span;
        let end = Pos::from_usize(span.start.to_usize() + text.len());
        pick.span = Span::new(span.start, end);
        if let Some(editor) = self.editor.as_mut() {
            editor.push(ambre_canvas::EditIntent::Replace {
                start: span.start,
                end: span.end,
                text,
            });
        }
        self.reset_blink();
    }

    /// Answer a pointer event while a drag writes a reference.
    fn drag_pick(&mut self, ev: &InputEvent) -> Option<Consumed> {
        match ev {
            InputEvent::PointerMove { at } => {
                self.drag_point = Some(*at);
                self.follow_pick();
                Some(Consumed::Yes)
            }
            InputEvent::PointerUp { .. } => {
                self.drop_reference();
                Some(Consumed::Yes)
            }
            // A key ends the drag, then acts.
            _ => {
                self.drop_reference();
                self.handle_pick(ev)
            }
        }
    }

    /// End the drag that writes a reference, which stays as it reads.
    pub(super) fn drop_reference(&mut self) {
        let Some(pick) = self.pick.as_mut().filter(|p| p.held.is_some()) else {
            return;
        };
        pick.held = None;
        self.drag_point = None;
        self.hover_cursor = GridCursor::Unset;
        self.set_cursor(GridCursor::Unset);
    }

    /// Point the held pick at the cell the drag is on.
    pub(super) fn follow_pick(&mut self) {
        let Some((at, pick)) = self.drag_point.zip(self.pick.as_ref()) else {
            return;
        };
        let Some(cell) = self.state.drag_cell_at(at) else {
            return;
        };
        match pick.held {
            Some(Hold::Carry { by, cells }) => {
                let carried = carried(cells, by, cell);
                if carried.bottom_right != pick.lead {
                    if let Some(pick) = self.pick.as_mut() {
                        pick.from = carried.top_left;
                    }
                    self.write_pick(carried.bottom_right);
                }
            }
            _ if cell != pick.lead => self.write_pick(cell),
            _ => {}
        }
    }

    /// Move the picked reference by one cell, or pick the one beside the
    /// active cell (`TRAME-UI-363`). With Shift it stretches.
    fn step_pick(&mut self, rows: Delta<Row>, cols: Delta<Col>, mods: Flags<ModifierKeys>) -> bool {
        let extend = mods.contains(ModifierKeys::SHIFT);
        if self.pick.is_none() {
            let Some((text, held)) = self.held_text() else {
                return false;
            };
            let Some(span) = ambre_xlsx::formula::reference_place(&text, held) else {
                return false;
            };
            let from = match &self.editor {
                Some(editor) if !self.editor_is_away() => editor.at,
                _ => self.state.active_cell(),
            };
            self.start_pick(span, from, Lines::Cells, None);
        }
        let Some(pick) = self.pick.as_ref() else {
            return false;
        };
        let lead = self.state.step_from(pick.lead, rows, cols);
        let lead = if extend {
            lead
        } else {
            self.state.snap_to_master(lead)
        };
        if let Some(pick) = self.pick.as_mut() {
            pick.lines = Lines::Cells;
            if !extend {
                pick.from = lead;
            }
        }
        self.write_pick(lead);
        if let Some(scroll) = self.state.scroll_to_rect(CellRect::cell(lead)) {
            self.viewport_changed = true;
            self.pending_viewport.coalesce(scroll);
        }
        true
    }

    /// The reference whose frame `at` is on, the corner within `corner`.
    fn frame_at(&self, at: Point<Px<View>>, corner: f64) -> Option<(ShownRef, FramePart)> {
        let (x, y) = (f64::from(at.x.get()), f64::from(at.y.get()));
        let near = |a: f64, b: f64, reach: f64| (a - b).abs() <= reach;
        let hit = |found: &ShownRef| {
            let r = self.state.range_pixel_rect(found.cells)?;
            // Whole lines run past the grid, so nothing of them can be held.
            let last = self.state.cell_pixel_rect(found.cells.bottom_right);
            if found.cells.bottom_right.row == crate::LAST_ROW
                || found.cells.bottom_right.col == crate::LAST_COL
            {
                return None;
            }
            if last.is_some() && near(x, r.x1, corner) && near(y, r.y1, corner) {
                return Some(FramePart::Corner);
            }
            let in_x = (r.x0 - FRAME_REACH..=r.x1 + FRAME_REACH).contains(&x);
            let in_y = (r.y0 - FRAME_REACH..=r.y1 + FRAME_REACH).contains(&y);
            let on_x = near(x, r.x0, FRAME_REACH) || near(x, r.x1, FRAME_REACH);
            let on_y = near(y, r.y0, FRAME_REACH) || near(y, r.y1, FRAME_REACH);
            ((on_x && in_y) || (on_y && in_x)).then_some(FramePart::Side)
        };
        let refs = &self.state.formula_refs;
        let on = |part: FramePart| {
            refs.iter()
                .rev()
                .find(|found| hit(found) == Some(part))
                .map(|found| (found.clone(), part))
        };
        on(FramePart::Corner).or_else(|| on(FramePart::Side))
    }

    /// Show what a press would take of the frame under the pointer.
    fn hover_pick(&mut self, at: Point<Px<View>>) {
        let cursor = if self.pointer_in_editor(at) {
            GridCursor::Unset
        } else {
            match self.frame_at(at, CORNER_REACH) {
                Some((_, FramePart::Corner)) => GridCursor::FallingResize,
                Some((_, FramePart::Side)) => GridCursor::Move,
                None => GridCursor::Unset,
            }
        };
        if cursor != self.hover_cursor {
            self.hover_cursor = cursor;
            self.set_cursor(cursor);
        }
    }

    /// Read the references of the open formula again, once the paint flush
    /// settled its text. The editor colours them all, and the grid frames
    /// those of the sheet shown.
    pub(super) fn read_references(&mut self, font_cx: &mut FontContext) {
        let refs = match self.editor.as_ref() {
            Some(editor) => shown_refs(&editor.text()),
            None => Vec::new(),
        };
        if let Some(editor) = self.editor.as_mut()
            && editor.composition().is_none()
        {
            let palette = self.theme.chrome_palette();
            let spans = refs
                .iter()
                .map(|found| ambre_canvas::TextSpan {
                    range: found.span,
                    color: Some(found.ink.on_canvas(palette)),
                    ..Default::default()
                })
                .collect();
            if editor.spans() != spans {
                editor.set_spans(font_cx, spans);
            }
        }
        let place = <SheetShown as ambre_core::Flag>::from_bool(self.editor_is_away());
        let shown = self.state.shown_sheet_name();
        self.state.formula_refs = refs
            .into_iter()
            .filter(|found| found.reads(shown, place))
            .collect();
    }

    /// The sheet shown changed under an open session. A formula stays open,
    /// and its next reference names the sheet. Any other text is written
    /// where it was typed (`TRAME-UI-361`).
    ///
    /// `editing` is the session the Logic thread held as the sheet changed.
    /// Another one opened after the switch left, so it is of the new sheet.
    pub(super) fn leave_sheet_of_edit(
        &mut self,
        editing: Option<ambre_bus::Token<crate::EditSession>>,
    ) {
        self.pick = None;
        self.editor_text_drag = false;
        let shown = self.state.active_sheet.clone();
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if editing != Some(editor.session) {
            editor.sheet = shown;
        }
        let (at, formula) = (editor.at, editor.text().starts_with('='));
        if self.editor_is_away() {
            if !formula && self.pending_commit.is_none() {
                self.pending_commit = Some(PendingCommit::Stay);
            }
        } else {
            self.park_input_on(at);
        }
        self.edit_dirty = true;
        self.text_input.focus();
    }

    /// Show the sheet of a formula again once its session ends elsewhere.
    pub(super) fn return_to_sheet(&mut self, home: Id<ambre_core::id::Sheet>) {
        if home == self.state.active_sheet {
            return;
        }
        let back = TrameCommand::ActivateSheet { sheet_id: home };
        if self.send_command_lossless(back).is_err() {
            tracing::error!("Trame: the outbox is full, the sheet of the formula did not return");
        }
    }
}

/// The step an arrow key asks for.
fn arrow(key: Key) -> Option<(Delta<Row>, Delta<Col>)> {
    let step = |rows, cols| Some((Delta::<Row>::new(rows), Delta::<Col>::new(cols)));
    match key {
        Key::ArrowUp => step(-1, 0),
        Key::ArrowDown => step(1, 0),
        Key::ArrowLeft => step(0, -1),
        Key::ArrowRight => step(0, 1),
        _ => None,
    }
}

/// `cells` carried by the pointer from the cell `by` to `to`, kept on the
/// grid whole.
fn carried(cells: CellRect, by: CellPos, to: CellPos) -> CellRect {
    let (first, last) = (cells.top_left, cells.bottom_right);
    let (tall, wide) = (last.row - first.row, last.col - first.col);
    let row = (first.row + (to.row - by.row)).min(crate::LAST_ROW + tall.reversed());
    let col = (first.col + (to.col - by.col)).min(crate::LAST_COL + wide.reversed());
    CellRect::spanning(CellPos::new(row, col), CellPos::new(row + tall, col + wide))
}
