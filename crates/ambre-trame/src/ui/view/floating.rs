//! TrameView: what a pointer and a key do to a chart over the cells.

use super::*;
use ambre_canvas::PointerButton;
use ambre_commands::{Key, ModifierKeys};
use ambre_core::id::Floating;
use ambre_core::{Commands, Flag as _, Flags, Point, Px, StaticKey, StepDirection, View};
use ambre_draw::{Consumed, Vec2};

use crate::message::{FloatingWrite, StackEnd};
use crate::ui::floating::{FloatingDrag, Grip, ShapeKept, Side};

/// How far an arrow moves an object, and how far with Shift, on the sheet.
const NUDGE: f64 = 1.0;
const NUDGE_FAR: f64 = 10.0;

impl TrameView {
    /// Answer `ev` for the objects over the cells, or `None` when it is the
    /// grid's. A press or a key that goes to the cells leaves the object.
    pub(crate) fn handle_floating(&mut self, ev: &InputEvent) -> Option<Consumed> {
        if self.state.floating.drag().is_some() {
            return self.drag_floating(ev);
        }
        if self.holds_a_grid_drag() {
            return None;
        }
        match ev {
            InputEvent::PointerDown { at, button, mods } => {
                self.press_floating(*at, *button, *mods)
            }
            InputEvent::PointerMove { at } => self.hover_floating(*at),
            InputEvent::DoubleClick { at } => self.state.floating_at(*at).map(|_| Consumed::Yes),
            _ if self.state.floating.selected().is_none() => None,
            InputEvent::Key { key, mods } => self.floating_key(*key, *mods),
            // A text has no cell to go to while an object is selected.
            InputEvent::Text { .. }
            | InputEvent::CompositionUpdate { .. }
            | InputEvent::CompositionEnd { .. } => Some(Consumed::Yes),
            _ => None,
        }
    }

    /// Whether a drag of the grid holds the pointer.
    fn holds_a_grid_drag(&self) -> bool {
        self.selecting_drag
            || self.fill_drag.is_some()
            || self.axis_drag.is_some()
            || self.reorder_drag.is_some()
            || self.resize_drag.is_some()
    }

    /// The selected chart, as the context panel shows it.
    #[cfg_attr(
        all(not(target_arch = "wasm32"), not(test)),
        expect(dead_code, reason = "the browser frame alone publishes it")
    )]
    pub(crate) fn chart_shown(&self) -> Option<crate::ui::chart_panel::ChartPanel> {
        let view = self.state.floating.selected()?;
        crate::ui::chart_panel::ChartPanel::of(&self.state.active_sheet, view)
    }

    /// Select `id`, or leave the objects with `None`.
    pub(crate) fn select_floating(&mut self, id: Option<Id<Floating>>) {
        if self.state.floating.selected().map(|view| &view.id) == id.as_ref() {
            return;
        }
        self.state.floating.select(id);
        self.edit_dirty = true;
        self.announce_floating();
    }

    /// Select the object one `step` from the selected one, and show it.
    fn select_beside(&mut self, step: StepDirection) {
        let next = self.state.floating.beside(step);
        self.select_floating(next);
        self.reveal_floating();
    }

    /// Scroll the sheet to the selected object when it is out of view
    /// (`TRAME-UI-359`).
    fn reveal_floating(&mut self) {
        let Some(view) = self.state.floating.selected() else {
            return;
        };
        let shown = crate::ui::renderer::Pane::SCROLLED.region(&self.state);
        if shown.union(self.state.floating_rect(view)) == shown {
            return;
        }
        let cells = self.state.floating_cells(view);
        if let Some(scroll) = self.state.scroll_to_rect(cells) {
            self.pending_viewport.coalesce(scroll);
            self.needs_full = true;
            self.viewport_changed = true;
        }
    }

    /// Take the objects the Logic thread answers with. A new one is selected,
    /// and a deleted one gives the cells back, so each is said.
    pub(super) fn take_floating(&mut self, sheet: crate::message::FloatingSheet) {
        let before = self.state.floating.selected().map(|view| view.id.clone());
        self.state.floating.take(sheet);
        self.needs_full = true;
        if self.state.floating.selected().map(|view| &view.id) != before.as_ref() {
            self.announce_floating();
            self.reveal_floating();
        }
    }

    /// Say the selected object, or the active cell once none is.
    fn announce_floating(&mut self) {
        if let Some(view) = self.state.floating.selected() {
            let words = crate::ui::floating::spoken(view);
            self.text_input.announce(&words);
        } else {
            self.announce_active();
        }
    }

    fn press_floating(
        &mut self,
        at: Point<Px<View>>,
        button: PointerButton,
        mods: Flags<ModifierKeys>,
    ) -> Option<Consumed> {
        let Some((view, grip, pane)) = self.state.floating_at(at) else {
            self.select_floating(None);
            return None;
        };
        let (id, rect) = (view.id.clone(), self.state.floating_rect(view));
        self.text_input.focus();
        self.select_floating(Some(id.clone()));
        match button {
            PointerButton::Primary => {
                let from = pane.point(&self.state, at);
                let drag = FloatingDrag::new(id, grip, pane, from, rect, shape_of(mods));
                self.state.floating.hold(Some(drag));
                self.set_cursor(cursor_of(grip));
                Some(Consumed::Yes)
            }
            _ => {
                self.set_ctx_scope(crate::ui::grid::CtxScope::Chart);
                Some(Consumed::No)
            }
        }
    }

    /// Take the selected object under a finger that went down at `at`.
    pub(crate) fn hold_floating(&mut self, at: Point<Px<View>>) -> Consumed {
        let selected = self.state.floating.selected().map(|view| &view.id);
        let under = self.state.floating_at(at).map(|(view, ..)| &view.id);
        if selected.is_none() || selected != under {
            return Consumed::No;
        }
        self.press_floating(at, PointerButton::Primary, ModifierKeys::NONE)
            .unwrap_or(Consumed::No)
    }

    /// Follow a held object, drop it, or put it back.
    fn drag_floating(&mut self, ev: &InputEvent) -> Option<Consumed> {
        match ev {
            InputEvent::PointerMove { at } => {
                let mut drag = self.state.floating.drag()?.clone();
                let point = drag.pane().point(&self.state, *at);
                drag.follow(point);
                self.state.floating.hold(Some(drag));
                self.data_dirty = true;
            }
            InputEvent::PointerUp { at, mods, .. } => self.drop_floating(Some((*at, *mods))),
            InputEvent::Key { key, .. } if *key == Key::Escape => {
                self.state.floating.hold(None);
                self.set_cursor(GridCursor::Unset);
                self.data_dirty = true;
            }
            _ => {}
        }
        Some(Consumed::Yes)
    }

    /// The object stays where the pointer let it go. A finger lifts where it
    /// last moved, and names no point.
    pub(crate) fn drop_floating(&mut self, at: Option<(Point<Px<View>>, Flags<ModifierKeys>)>) {
        let Some(drag) = self.state.floating.drag().cloned() else {
            return;
        };
        self.state.floating.hold(None);
        self.data_dirty = true;
        let id = drag.id().clone();
        let rect = match at {
            Some((at, mods)) => {
                let point = drag.pane().point(&self.state, at);
                drag.released(point, shape_of(mods))
            }
            None => drag.now(),
        };
        if let Some(rect) = rect {
            self.place_floating(id, rect);
        }
    }

    /// Stand the object `id` in the box `rect`, one step of the history. A
    /// refused send leaves it where it was (`BUS-018`).
    fn place_floating(&mut self, id: Id<Floating>, rect: ambre_draw::Rect) {
        let held = self.state.floating.all().find(|view| view.id == id);
        let Some(before) = held.map(|view| *self.state.floating.place(view)) else {
            return;
        };
        let place = self.state.floating_place_of(rect, &before);
        if place == before {
            return;
        }
        let write = FloatingWrite::Place {
            id: id.clone(),
            place,
        };
        if self.send_floating(write).is_ok() {
            self.state.floating.drop_at(id, place);
        }
        self.data_dirty = true;
    }

    /// Send a write to the objects of the sheet shown.
    pub(crate) fn send_floating(&mut self, write: FloatingWrite) -> Result<(), SendError> {
        let sheet_id = self.state.active_sheet.clone();
        let sent = self.send_command_lossless(TrameCommand::Floating { sheet_id, write });
        if sent.is_err() {
            tracing::error!("Trame: a change to a chart was dropped");
        }
        sent
    }

    /// Show what a press here would do.
    fn hover_floating(&mut self, at: Point<Px<View>>) -> Option<Consumed> {
        let (_, grip, _) = self.state.floating_at(at)?;
        let cursor = cursor_of(grip);
        if cursor != self.hover_cursor {
            self.hover_cursor = cursor;
            self.set_cursor(cursor);
        }
        if self.state.insert_hint.take().is_some() | self.state.hover_header.take().is_some() {
            self.edit_dirty = true;
        }
        Some(Consumed::No)
    }

    /// A key while an object is selected.
    fn floating_key(&mut self, key: Key, mods: Flags<ModifierKeys>) -> Option<Consumed> {
        let plain = mods == ModifierKeys::NONE;
        let shift = mods == ModifierKeys::SHIFT;
        let by = if shift { NUDGE_FAR } else { NUDGE };
        let nudge = match key {
            Key::ArrowLeft => Some(Vec2::new(-by, 0.0)),
            Key::ArrowRight => Some(Vec2::new(by, 0.0)),
            Key::ArrowUp => Some(Vec2::new(0.0, -by)),
            Key::ArrowDown => Some(Vec2::new(0.0, by)),
            _ => None,
        };
        match (key, nudge) {
            (_, Some(by)) if plain || shift => self.nudge_floating(by),
            (Key::Escape, _) => self.select_floating(None),
            (Key::Delete | Key::Backspace, _) if plain => self.remove_floating(),
            (Key::Tab, _) if plain || shift => {
                let step = if shift {
                    StepDirection::Backward
                } else {
                    StepDirection::Forward
                };
                self.select_beside(step);
            }
            // They name a cell to edit, and no cell is selected.
            (Key::Enter | Key::F(ambre_commands::FunctionKey::F2), _) => {}
            // A chord belongs to the chrome, and a letter to the text pipe.
            (Key::Char(_) | Key::Space, _) => return Some(Consumed::No),
            _ => {
                self.select_floating(None);
                return None;
            }
        }
        Some(Consumed::Yes)
    }

    /// Move the selected object by `by`, never before the first cell.
    fn nudge_floating(&mut self, by: Vec2) {
        let Some(view) = self.state.floating.selected() else {
            return;
        };
        let (id, rect) = (view.id.clone(), self.state.floating_rect(view));
        let at = rect.origin() + by;
        let at = ambre_draw::Point::new(at.x.max(0.0), at.y.max(0.0));
        self.place_floating(id, rect.with_origin(at));
    }

    /// Delete the selected object.
    pub(crate) fn remove_floating(&mut self) {
        let Some(view) = self.state.floating.selected() else {
            return;
        };
        let id = view.id.clone();
        let _ = self.send_floating(FloatingWrite::Remove { id });
    }

    /// Run `id` when it is a command of the charts. One that acts on the
    /// selected chart does nothing without one.
    pub(crate) fn run_chart_command(&mut self, id: StaticKey<Commands>) -> Consumed {
        use crate::ui::commands::{
            CHART_BACK, CHART_COMMANDS, CHART_FRONT, DELETE_CHART, DUPLICATE_CHART, INSERT_CHART,
            NEXT_CHART,
        };
        if !CHART_COMMANDS.contains(&id) {
            return Consumed::No;
        }
        let chart = self.state.floating.selected().map(|view| view.id.clone());
        let write = match (id, chart) {
            (INSERT_CHART, _) => {
                self.insert_chart();
                return Consumed::Yes;
            }
            (NEXT_CHART, _) => {
                self.select_beside(StepDirection::Forward);
                return Consumed::Yes;
            }
            (CHART_FRONT, Some(id)) => FloatingWrite::Stack {
                id,
                to: StackEnd::Front,
            },
            (CHART_BACK, Some(id)) => FloatingWrite::Stack {
                id,
                to: StackEnd::Back,
            },
            (DUPLICATE_CHART, Some(id)) => FloatingWrite::Duplicate { id },
            (DELETE_CHART, Some(id)) => FloatingWrite::Remove { id },
            _ => return Consumed::Yes,
        };
        let _ = self.send_floating(write);
        Consumed::Yes
    }

    /// Make a chart of the selection beside it, at once (`TRAME-UI-334`). The
    /// answer of the Logic thread selects it.
    pub(crate) fn insert_chart(&mut self) {
        let range = self.state.chart_range();
        let place = self.state.new_chart_place(range);
        let _ = self.send_floating(FloatingWrite::AddChart { range, place });
    }
}

/// Shift keeps the shape of a resize, and the line of a move.
fn shape_of(mods: Flags<ModifierKeys>) -> ShapeKept {
    ShapeKept::from_bool(mods.contains(ModifierKeys::SHIFT))
}

/// The cursor over `grip`, and while it is held.
const fn cursor_of(grip: Grip) -> GridCursor {
    match (grip.across, grip.down) {
        (Side::Middle, Side::Middle) => GridCursor::Move,
        (Side::Middle, _) => GridCursor::HeightResize,
        (_, Side::Middle) => GridCursor::WidthResize,
        (Side::Start, Side::Start) | (Side::End, Side::End) => GridCursor::FallingResize,
        _ => GridCursor::RisingResize,
    }
}
