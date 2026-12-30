//! TrameView: what a pointer and a key do to a chart or a picture over the
//! cells.

use super::*;
use ambre_canvas::PointerButton;
use ambre_commands::{Key, ModifierKeys};
use ambre_core::id::Floating;
use ambre_core::{Commands, Flag as _, Flags, Point, Px, StaticKey, StepDirection, View};
use ambre_draw::{Consumed, Vec2};

use crate::message::{FloatingBody, FloatingWrite, StackEnd};
use crate::ui::floating::{FloatingDrag, Grip, PointedNews, ShapeKept, Side};
use crate::ui::grid::CtxScope;
use crate::ui::picture_panel::ObjectPanel;
use ambre_bus::PictureTarget;

/// How far an arrow moves an object, and how far with Shift, on the sheet.
const NUDGE: f64 = 1.0;
const NUDGE_FAR: f64 = 10.0;

/// The room the bar of a chart takes beside it, in canvas pixels.
const BAR_ROOM: Px<ambre_core::View> = Px::<ambre_core::View>::new(56.0);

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

    /// Say the value of the mark under the pointer, and nothing once the user
    /// presses, scrolls or types (`TRAME-UI-379`).
    pub(super) fn follow_mark(&mut self, ev: &InputEvent) {
        let mark = match ev {
            InputEvent::PointerMove { at }
                if self.state.floating.drag().is_none() && !self.holds_a_grid_drag() =>
            {
                self.state.mark_under(*at)
            }
            _ => None,
        };
        if self.state.floating.point(mark) == PointedNews::Changed {
            self.edit_dirty = true;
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

    /// The selected object, as the context panel shows it.
    pub(crate) fn object_shown(&self) -> Option<ObjectPanel> {
        let view = self.state.floating.selected()?;
        ObjectPanel::of(&self.state.active_sheet, view)
    }

    /// The scope of the menu over the selected object.
    fn object_scope(&self) -> CtxScope {
        match self.state.floating.selected().map(|view| &view.body) {
            Some(FloatingBody::Picture(_)) => CtxScope::Picture,
            _ => CtxScope::Chart,
        }
    }

    /// What the drag under way keeps when the user holds `mods`.
    fn kept(&self, grip: Grip, mods: Flags<ModifierKeys>) -> ShapeKept {
        let asked = ShapeKept::from_bool(mods.contains(ModifierKeys::SHIFT));
        let selected = self.state.floating.selected();
        selected.map_or(asked, |view| grip.kept(&view.body, asked))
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
                let drag = FloatingDrag::new(id, grip, pane, from, rect, self.kept(grip, mods));
                self.state.floating.hold(Some(drag));
                self.set_cursor(cursor_of(grip));
                Some(Consumed::Yes)
            }
            _ => {
                self.set_ctx_scope(self.object_scope());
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
                let kept = self.kept(drag.grip(), mods);
                drag.released(point, kept)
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
            (Key::ContextMenu, _) if plain || shift => self.open_chart_menu(),
            (Key::F(ambre_commands::FunctionKey::F10), _) if shift => self.open_chart_menu(),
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

    /// Where the bar of the selected chart stands: above it, or below it where
    /// the grid leaves no room above. `None` while the user drags the chart,
    /// and once it is scrolled out of view.
    pub(super) fn chart_bar_anchor(&self) -> Option<crate::ui::panel::RangeBarAnchor> {
        use crate::ui::panel::{BarOver, RangeBarAnchor};
        let view = self.state.floating.selected()?;
        if self.state.floating.drag().is_some() {
            return None;
        }
        let state = &self.state;
        let camera = crate::ui::renderer::Pane::SCROLLED.camera(state);
        let rect = camera.transform_rect_bbox(state.floating_rect(view));
        let (top, foot) = (state.header_h().get(), state.grid_bottom().get());
        let (left, right) = (state.header_w().get(), state.canvas_width.get());
        if rect.y1 <= top || rect.y0 >= foot || rect.x1 <= left || rect.x0 >= right {
            return None;
        }
        let room = f64::from(BAR_ROOM.get());
        let below = rect.y0 - top < room && rect.y1 + room <= foot;
        let (y, over) = if below {
            (rect.y1, BarOver::ChartFoot)
        } else {
            (rect.y0.max(top), BarOver::ChartTop)
        };
        let x = rect.center().x.clamp(left, right.max(left));
        Some(RangeBarAnchor {
            at: super::view_point(ambre_draw::Point::new(x, y)),
            over,
            right: self.canvas_right(),
        })
    }

    /// Open the menu of the selected chart from a key, beside it
    /// (`TRAME-UI-375`).
    fn open_chart_menu(&mut self) {
        let Some(view) = self.state.floating.selected() else {
            return;
        };
        let camera = crate::ui::renderer::Pane::SCROLLED.camera(&self.state);
        let rect = camera.transform_rect_bbox(self.state.floating_rect(view));
        let at = self.menu_beside(Px::new(rect.x1), Px::new(rect.y0));
        self.publish_menu(self.object_scope(), Some(at));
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
            CHART_BACK, CHART_FRONT, COPY_CHART_PICTURE, DELETE_CHART, DELETE_PICTURE,
            DUPLICATE_CHART, DUPLICATE_PICTURE, INSERT_CHART, NEXT_CHART, PICTURE_BACK,
            PICTURE_FRONT, SAVE_CHART_PICTURE, SWITCH_CHART,
        };
        if !crate::ui::chart_commands::runs_on_objects(id) {
            return Consumed::No;
        }
        let of_picture = crate::ui::picture_panel::PICTURE_ACTS.contains(&id);
        let selected = self.state.floating.selected();
        let chart = selected
            .filter(|view| of_picture == matches!(view.body, FloatingBody::Picture(_)))
            .map(|view| view.id.clone());
        let write = match (id, chart) {
            (INSERT_CHART, _) => {
                self.insert_chart();
                return Consumed::Yes;
            }
            (NEXT_CHART, _) => {
                self.select_beside(StepDirection::Forward);
                return Consumed::Yes;
            }
            (CHART_FRONT | PICTURE_FRONT, Some(id)) => FloatingWrite::Stack {
                id,
                to: StackEnd::Front,
            },
            (CHART_BACK | PICTURE_BACK, Some(id)) => FloatingWrite::Stack {
                id,
                to: StackEnd::Back,
            },
            (COPY_CHART_PICTURE, Some(chart)) => {
                self.copy_picture(chart);
                return Consumed::Yes;
            }
            (SAVE_CHART_PICTURE, Some(chart)) => {
                let _ = self.ask_picture(chart, PictureTarget::File);
                return Consumed::Yes;
            }
            (SWITCH_CHART, Some(_)) => {
                let shown = self.object_shown();
                let swapped = shown.and_then(|object| object.chart()?.swapped());
                if let Some(swapped) = swapped {
                    let _ = self.send_command_lossless(swapped);
                }
                return Consumed::Yes;
            }
            (DUPLICATE_CHART | DUPLICATE_PICTURE, Some(id)) => FloatingWrite::Duplicate { id },
            (DELETE_CHART | DELETE_PICTURE, Some(id)) => FloatingWrite::Remove { id },
            _ => return Consumed::Yes,
        };
        let _ = self.send_floating(write);
        Consumed::Yes
    }

    /// Cut or copy the selected chart (`TRAME-UI-380`). The Logic thread keeps
    /// it for a paste in this document, and answers its cells for one
    /// elsewhere.
    pub(super) fn clip_chart(&mut self, write: ClipboardWrite) -> ambre_bus::CopyOutcome {
        use ambre_bus::CopyOutcome;
        let selected = self.state.floating.selected();
        let Some(id) = selected
            .filter(|view| !matches!(view.body, FloatingBody::Later))
            .map(|view| view.id.clone())
        else {
            return CopyOutcome::Nothing;
        };
        let ticket = self.copies.ticket();
        let sent = match write {
            ClipboardWrite::Cut => self.send_floating(FloatingWrite::Cut { ticket, id }),
            ClipboardWrite::Copy => self.send_command_lossless(TrameCommand::CopyChart(ticket, id)),
        };
        if sent.is_err() {
            return CopyOutcome::Nothing;
        }
        self.copies.asked(ticket);
        self.chart_held = Some(ticket);
        self.cut_pending = None;
        self.state.clipboard_anchor = None;
        self.edit_dirty = true;
        CopyOutcome::Deferred
    }

    /// Paste the chart held under `ticket`: beside the selected chart, or with
    /// its corner on the active cell.
    pub(super) fn paste_chart(&mut self, ticket: ambre_bus::CopyTicket) {
        let near = self.state.floating.selected().map(|view| view.id.clone());
        let at = self.state.active_cell();
        let _ = self.send_floating(FloatingWrite::Paste { ticket, near, at });
    }

    /// Copy the picture of `chart`. It takes the place of the last copy, so
    /// the cells of a cut stay where they are.
    fn copy_picture(&mut self, chart: Id<Floating>) {
        let ticket = self.copies.ticket();
        let asked = self.ask_picture(chart, PictureTarget::Clipboard(ticket));
        if asked.is_err() {
            return;
        }
        self.copies.asked(ticket);
        self.chart_held = None;
        self.cut_pending = None;
        self.state.clipboard_anchor = None;
        self.edit_dirty = true;
        self.picture_steps
            .push(ambre_bus::PictureStep::Asked(ticket));
    }

    /// Ask the Logic thread for the picture of `chart` (`CHART-048`). It
    /// writes nothing, so a reader may ask too (`CHART-049`).
    fn ask_picture(&mut self, chart: Id<Floating>, to: PictureTarget) -> Result<(), SendError> {
        let picture = crate::message::ChartPicture {
            chart,
            to,
            language: ambre_commands::shown_locale(),
        };
        let picture = crate::message::TrameExport::Picture(picture);
        self.send_command_lossless(TrameCommand::export(picture))
    }

    /// Make a chart of the selection beside it, at once (`TRAME-UI-334`). The
    /// answer of the Logic thread selects it.
    pub(crate) fn insert_chart(&mut self) {
        let range = self.state.chart_range();
        let place = self.state.new_chart_place(range);
        let _ = self.send_floating(FloatingWrite::AddChart { range, place });
    }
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
