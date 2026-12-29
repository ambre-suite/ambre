// ambre-trame/src/ui/view/input.rs
// TrameView: keyboard and pointer navigation, wheel and momentum scrolling, touch pans.

use super::*;
use ambre_canvas::PointerButton;
use ambre_commands::{FunctionKey, Key, KeyChar, ModifierKeys, SelectionMode};
use ambre_core::index::{Delta, Pos};
use ambre_core::{Flags, StepDirection};
use ambre_core::{Instant, PageLoad};
use ambre_core::{Point, Px, View};
use ambre_draw::Consumed;
use ambre_draw::kinetic::Release;

impl TrameView {
    /// Input routing while NOT editing a cell.
    pub(crate) fn handle_input_nav(&mut self, ev: &InputEvent) -> Consumed {
        match ev {
            // A content click focuses the pipe and (re)selects the clicked cell,
            // so typing or IME can start there (spec: canvas click ->
            // textarea.focus). Shift extends the range to the clicked cell;
            // Ctrl adds it as a disjoint range; a plain click collapses to it and
            // arms a drag-to-select. A press on the fill handle (bottom-right of
            // the selection) arms an autofill drag instead of a new selection
            // (`trame-autofill`). Checked before the plain selection press so the
            // ~7px handle wins the hit.
            //
            // A click on an in-canvas autofilter button (`trame-shared-filter`)
            // selects the button's column on the region's header row. It then
            // raises the one-shot intent so the launcher opens the FilterPopover
            // for that column. That is the same path as the context-menu entry,
            // so there is one filter code path. Tested before the fill handle /
            // cells so the small button wins.
            InputEvent::PointerDown {
                at,
                button: PointerButton::Primary,
                ..
            } if self.fill_drag.is_none() && self.state.filter_button_at(*at).is_some() => {
                if let Some(at) = self.state.filter_button_at(*at) {
                    self.text_input.focus();
                    self.select_cell(at);
                    self.filter_open.publish();
                }
                Consumed::Yes
            }
            // A press on the arrow of a list cell opens its values
            // (`TRAME-UI-247`). The arrow sits on the active cell, so the
            // selection stays.
            InputEvent::PointerDown {
                at,
                button: PointerButton::Primary,
                ..
            } if self.fill_drag.is_none() && self.state.list_button_at(*at) => {
                self.text_input.focus();
                let _ = self.open_cell_list();
                Consumed::Yes
            }
            InputEvent::PointerDown {
                at,
                button: PointerButton::Primary,
                ..
            } if self.fill_drag.is_none() && self.state.fill_handle_at(*at) => {
                self.text_input.focus();
                // A merged-cell source fills block by block (Excel behaviour), so
                // capture the merge-expanded source and its block granularity.
                let bounds = self.state.selection.selected().every_cell();
                let src = self.state.expand_to_merges(bounds);
                let block = self.state.fill_source_block(bounds);
                self.fill_drag = Some((src, block));
                self.set_cursor(GridCursor::Crosshair);
                Consumed::Yes
            }
            // Dragging the handle grows the destination rectangle, locked to the
            // dominant axis (a fill handle never fills two directions at once).
            InputEvent::PointerMove { at } if self.fill_drag.is_some() => {
                self.drag_point = Some(*at);
                self.follow_drag();
                Consumed::Yes
            }
            // Release: emit the fill, grow the selection over the filled range,
            // and clear the drag/preview.
            InputEvent::PointerUp { mods, .. } if self.fill_drag.is_some() => {
                self.drag_point = None;
                self.end_fill_drag(*mods);
                Consumed::Yes
            }
            // A press on a header strip (`trame-headers`) acts by zone. The body does
            // a whole-column/row select (Shift extends, drag sweeps); the corner does
            // select-all; a border band arms a resize drag (`trame-resize`). Checked
            // before the grid-cell press since headers sit outside the cell area
            // anyway.
            InputEvent::PointerDown {
                at,
                button: PointerButton::Primary,
                mods,
            } if self.fill_drag.is_none() && self.state.header_hit(*at).is_some() => {
                let Some(hit) = self.state.header_hit(*at) else {
                    return Consumed::No;
                };
                self.text_input.focus();
                match hit {
                    // Shift extends a band of the same axis.
                    HeaderHit::ColBody(c)
                        if mods.contains(ModifierKeys::SHIFT)
                            && self.state.selection.kind == SelKind::Cols =>
                    {
                        self.extend_axis(AxisPos::Col(c))
                    }
                    HeaderHit::RowBody(r)
                        if mods.contains(ModifierKeys::SHIFT)
                            && self.state.selection.kind == SelKind::Rows =>
                    {
                        self.extend_axis(AxisPos::Row(r))
                    }
                    HeaderHit::ColBody(c) => self.press_header(AxisPos::Col(c)),
                    HeaderHit::RowBody(r) => self.press_header(AxisPos::Row(r)),
                    HeaderHit::Corner => self.select_all(),
                    // Resize bands / inline-insert affordance: handled in the
                    // resize-drag wiring (`trame-resize`, `trame-headers`).
                    HeaderHit::ColBorder(c) => self.arm_col_resize(c, at.x),
                    HeaderHit::RowBorder(r) => self.arm_row_resize(r, at.y),
                    HeaderHit::ColInsert(c) => self.insert_col_at(c),
                    HeaderHit::RowInsert(r) => self.insert_row_at(r),
                }
                Consumed::Yes
            }
            // A header drag sweeps the whole-axis band to the column/row under the
            // cursor (even below/right of the header strip).
            InputEvent::PointerMove { at } if self.axis_drag.is_some() => {
                match self.axis_drag {
                    Some(SelKind::Cols) => {
                        if let Some(c) = self.state.col_at_x(at.x) {
                            self.extend_axis(AxisPos::Col(c));
                        }
                    }
                    Some(SelKind::Rows) => {
                        if let Some(r) = self.state.row_at_y(at.y) {
                            self.extend_axis(AxisPos::Row(r));
                        }
                    }
                    _ => {}
                }
                Consumed::Yes
            }
            InputEvent::PointerUp { .. } if self.axis_drag.is_some() => {
                self.axis_drag = None;
                Consumed::Yes
            }
            // Dragging a grabbed header moves the live insertion guide to the
            // boundary under the cursor (Excel-style reorder preview).
            InputEvent::PointerMove { at } if self.reorder_drag.is_some() => {
                let Some(grabbed) = self.reorder_drag else {
                    return Consumed::No;
                };
                let slot = match grabbed {
                    AxisPos::Col(_) => self.state.col_drop_slot(at.x).map(AxisPos::Col),
                    AxisPos::Row(_) => self.state.row_drop_slot(at.y).map(AxisPos::Row),
                };
                if let Some(slot) = slot
                    && self.state.reorder_preview != Some(slot)
                {
                    self.state.reorder_preview = Some(slot);
                    self.edit_dirty = true;
                }
                Consumed::Yes
            }
            // Release drops the grabbed column/row at the previewed slot, emitting
            // a `MoveColumn` / `MoveRow` unless it lands back on its origin.
            InputEvent::PointerUp { .. } if self.reorder_drag.is_some() => {
                self.end_reorder_drag();
                Consumed::Yes
            }
            // Dragging a header boundary moves the live guide line (`trame-resize`);
            // the release emits the resize and clears the preview.
            InputEvent::PointerMove { at } if self.resize_drag.is_some() => {
                self.update_resize_preview(*at);
                Consumed::Yes
            }
            InputEvent::PointerUp { .. } if self.resize_drag.is_some() => {
                self.end_resize_drag();
                Consumed::Yes
            }
            // Double-click on a header boundary auto-fits the column/row to its
            // cached content (`trame-resize`).
            InputEvent::DoubleClick { at }
                if matches!(
                    self.state.header_hit(*at),
                    Some(HeaderHit::ColBorder(_) | HeaderHit::RowBorder(_))
                ) =>
            {
                match self.state.header_hit(*at) {
                    Some(HeaderHit::ColBorder(c)) => self.auto_fit_col(c),
                    Some(HeaderHit::RowBorder(r)) => self.auto_fit_row(r),
                    _ => {}
                }
                Consumed::Yes
            }
            // A press with the modifier on a link cell follows the link. The
            // address goes to the host, and the selection stays as it was
            // (`TRAME-UI-217`, `TRAME-UI-220`). Any other cell takes the
            // modifier as a second rectangle (`TRAME-UI-219`).
            InputEvent::PointerDown {
                at,
                button: PointerButton::Primary,
                mods,
            } if mods.contains(ModifierKeys::PRIMARY)
                && !mods.contains(ModifierKeys::SHIFT)
                && self.link_at(*at).is_some() =>
            {
                if let Some(url) = self.link_at(*at) {
                    self.follow_link(url);
                }
                Consumed::Yes
            }
            InputEvent::PointerDown {
                at,
                button: PointerButton::Primary,
                mods,
            } => {
                self.text_input.focus();
                if let Some(at) = self.state.cell_at(*at) {
                    if mods.contains(ModifierKeys::SHIFT) {
                        self.extend_cell(at);
                    } else if mods.contains(ModifierKeys::PRIMARY) {
                        self.disjoin_cell(at);
                    } else {
                        self.select_cell(at);
                        // Arm drag-to-select: pointer moves now grow the range.
                        self.selecting_drag = true;
                    }
                }
                Consumed::Yes
            }
            // Drag with the button held grows the live selection rectangle to the
            // cell under the cursor (mouse range selection).
            InputEvent::PointerMove { at } if self.selecting_drag => {
                self.drag_point = Some(*at);
                self.follow_drag();
                Consumed::Yes
            }
            InputEvent::PointerUp { .. } if self.selecting_drag => {
                self.selecting_drag = false;
                self.drag_point = None;
                Consumed::Yes
            }
            // Bare hover (no button held) advertises the affordance under the cursor
            // (`trame-resize`, `trame-autofill`). A header boundary shows the
            // col/row-resize cursor, and a header body the select pointer. The fill
            // handle shows the crosshair, and a link the link cursor (`TRAME-UI-218`).
            // Everything else shows the default. Pure feedback.
            InputEvent::PointerMove { at } => {
                let hit = self.state.header_hit(*at);
                let cursor = match hit {
                    Some(HeaderHit::ColBorder(_)) => GridCursor::ColResize,
                    Some(HeaderHit::RowBorder(_)) => GridCursor::RowResize,
                    Some(_) => GridCursor::Pointer,
                    None if self.state.filter_button_at(*at).is_some() => GridCursor::Pointer,
                    None if self.state.fill_handle_at(*at) => GridCursor::Crosshair,
                    None if self.link_at(*at).is_some() => GridCursor::Pointer,
                    None => GridCursor::Unset,
                };
                if cursor != self.hover_cursor {
                    self.hover_cursor = cursor;
                    self.set_cursor(cursor);
                }
                // Show the inline "+" badge while hovering an insert zone.
                let insert = matches!(hit, Some(HeaderHit::ColInsert(_) | HeaderHit::RowInsert(_)))
                    .then_some(hit)
                    .flatten();
                if insert != self.state.insert_hint {
                    self.state.insert_hint = insert;
                    self.edit_dirty = true;
                }
                // Tint the hovered column/row header (chrome-consistent hover
                // feedback). Only the body zones tint; borders/insert bands keep
                // their resize/"+" affordances instead.
                let hover = match hit {
                    Some(
                        h @ (HeaderHit::ColBody(_) | HeaderHit::RowBody(_) | HeaderHit::Corner),
                    ) => Some(h),
                    _ => None,
                };
                if hover != self.state.hover_header {
                    self.state.hover_header = hover;
                    self.edit_dirty = true;
                }
                Consumed::No
            }
            // A right-click on a header selects the whole column/row (or all, on
            // the corner) before the DOM context menu opens. It also flags the
            // menu as header-scoped (`trame-context-menu`). A border/insert band
            // keeps the existing selection -- the header menu still acts on it. We
            // don't preventDefault here; the `contextmenu` listener owns the menu.
            InputEvent::PointerDown {
                at,
                button: PointerButton::Secondary,
                ..
            } if self.state.header_hit(*at).is_some() => {
                let Some(hit) = self.state.header_hit(*at) else {
                    return Consumed::No;
                };
                self.text_input.focus();
                use crate::ui::grid::CtxScope;
                let scope = match hit {
                    HeaderHit::ColBody(c) => {
                        self.select_axis(AxisPos::Col(c));
                        CtxScope::Column
                    }
                    HeaderHit::RowBody(r) => {
                        self.select_axis(AxisPos::Row(r));
                        CtxScope::Row
                    }
                    HeaderHit::Corner => {
                        self.select_all();
                        CtxScope::Corner
                    }
                    // Border / insert bands keep the current selection; scope the
                    // menu to the clicked axis so it still acts on that selection.
                    HeaderHit::ColBorder(_) | HeaderHit::ColInsert(_) => CtxScope::Column,
                    HeaderHit::RowBorder(_) | HeaderHit::RowInsert(_) => CtxScope::Row,
                };
                self.set_ctx_scope(scope);
                Consumed::No
            }
            // A right-click selects the cell under the cursor before the DOM
            // context menu opens on it (standard spreadsheet behaviour). We don't
            // preventDefault here -- the `contextmenu` listener owns the menu.
            InputEvent::PointerDown {
                at,
                button: PointerButton::Secondary,
                ..
            } => {
                self.text_input.focus();
                // Right-click inside the current multi-cell selection keeps it, so
                // a context menu can act on the range. Otherwise it collapses to
                // the clicked cell, like a left click.
                if let Some(at) = self.state.cell_at(*at)
                    && !self.state.selection.contains(at)
                {
                    self.select_cell(at);
                }
                self.set_ctx_scope(crate::ui::grid::CtxScope::Cell);
                Consumed::No
            }
            // Double-click opens an editor on the clicked cell's current text.
            InputEvent::DoubleClick { at } => {
                self.text_input.focus();
                if let Some(at) = self.state.cell_at(*at) {
                    self.select_cell(at);
                    self.begin_edit_on_content();
                }
                Consumed::Yes
            }
            // First printable text (latin or IME commit) opens an edit replacing
            // the cell, then applies the text.
            InputEvent::Text { text } => {
                self.begin_edit(String::new());
                self.edit_mode = EditMode::typed(text);
                if let Some(ed) = self.editor.as_mut() {
                    ed.insert(text);
                }
                self.edit_dirty = true;
                Consumed::Yes
            }
            InputEvent::CompositionUpdate { text } => {
                self.begin_edit(String::new());
                self.edit_mode = EditMode::typed(text);
                if let Some(ed) = self.editor.as_mut() {
                    ed.set_compose(text);
                }
                self.edit_dirty = true;
                Consumed::Yes
            }
            InputEvent::CompositionEnd { text } => {
                self.begin_edit(String::new());
                self.edit_mode = EditMode::typed(text);
                if let Some(ed) = self.editor.as_mut() {
                    ed.insert(text);
                }
                self.edit_dirty = true;
                Consumed::Yes
            }
            InputEvent::Key { key, mods } => {
                // `primary` is Ctrl, or Cmd on macOS: the jump modifier.
                // Shift extends the selection range across navigation keys
                // (Shift+arrows, Shift+Page, Shift+Home/End, Shift+Ctrl+End).
                let ext = if mods.contains(ModifierKeys::SHIFT) {
                    SelectionMode::Extend
                } else {
                    SelectionMode::Move
                };
                match *key {
                    // Alt+Down on a list cell opens its values (`TRAME-UI-247`).
                    Key::ArrowDown
                        if mods.contains(ModifierKeys::ALT) && self.open_cell_list().is_yes() =>
                    {
                        Consumed::Yes
                    }
                    // Alt with Left or Right goes through the pages of the
                    // browser, but on a Mac (`UI-THREAD-096`).
                    Key::ArrowLeft | Key::ArrowRight
                        if ambre_commands::text_chord(*key, *mods)
                            == Some(ambre_commands::TextChord::Browser) =>
                    {
                        Consumed::No
                    }
                    // Ctrl with an arrow goes to the edge of the block of
                    // filled cells, and Shift extends to it (`TRAME-UI-397`).
                    _ if crate::ui::block_jumps::of_chord(*key, *mods).is_some() => {
                        if let Some((toward, mode)) = crate::ui::block_jumps::of_chord(*key, *mods)
                        {
                            self.ask_content_end(crate::message::EndOf::Block(toward), mode);
                        }
                        Consumed::Yes
                    }
                    Key::ArrowUp => {
                        self.nav_move(Delta::<Row>::new(-1), Delta::<Col>::ZERO, ext);
                        Consumed::Yes
                    }
                    Key::ArrowDown => {
                        self.nav_move(Delta::<Row>::new(1), Delta::<Col>::ZERO, ext);
                        Consumed::Yes
                    }
                    Key::ArrowLeft => {
                        self.nav_move(Delta::<Row>::ZERO, Delta::<Col>::new(-1), ext);
                        Consumed::Yes
                    }
                    Key::ArrowRight => {
                        self.nav_move(Delta::<Row>::ZERO, Delta::<Col>::new(1), ext);
                        Consumed::Yes
                    }
                    // Tab / Shift+Tab walk columns; Enter / Shift+Enter walk rows
                    // (convention, `trame-selection`). These always collapse the
                    // selection: Shift is the reverse-direction modifier here, not
                    // a range extender. preventDefault keeps the browser from
                    // moving focus off the canvas.
                    Key::Tab if !mods.contains(ModifierKeys::PRIMARY) => {
                        self.step_tab(if mods.contains(ModifierKeys::SHIFT) {
                            StepDirection::Backward
                        } else {
                            StepDirection::Forward
                        });
                        Consumed::Yes
                    }
                    Key::Enter if !mods.contains(ModifierKeys::PRIMARY) => {
                        if mods.contains(ModifierKeys::SHIFT) {
                            let up = Delta::<Row>::new(-1);
                            self.nav_move(up, Delta::<Col>::ZERO, SelectionMode::Move);
                        } else {
                            self.step_enter();
                        }
                        Consumed::Yes
                    }
                    // Page Down / Up move by a full viewport height.
                    Key::PageDown | Key::PageUp => {
                        let way = if *key == Key::PageUp {
                            StepDirection::Backward
                        } else {
                            StepDirection::Forward
                        };
                        let from = self.state.selection.lead(ext).row;
                        let page = Delta::<Row>::from_len(self.state.page_from(from, way));
                        let step = match way {
                            StepDirection::Backward => page.reversed(),
                            StepDirection::Forward => page,
                        };
                        self.nav_move(step, Delta::<Col>::ZERO, ext);
                        Consumed::Yes
                    }
                    // Home: column 0 of the row; Ctrl+Home: top-left of the grid.
                    Key::Home if mods.contains(ModifierKeys::PRIMARY) => {
                        self.nav_goto(CellPos::ORIGIN, ext);
                        Consumed::Yes
                    }
                    Key::Home => {
                        let row = self.state.selection.lead(ext).row;
                        self.nav_goto(CellPos::new(row, Pos::<Col>::ZERO), ext);
                        Consumed::Yes
                    }
                    // End: last cell with content in the row; Ctrl+End: the last
                    // one of the sheet. Shift extends the range to it. The Logic
                    // thread alone holds every cell, so the cursor moves at its
                    // answer (`TRAME-UI-388`).
                    Key::End => {
                        let within = if mods.contains(ModifierKeys::PRIMARY) {
                            crate::message::EndOf::Sheet
                        } else {
                            crate::message::EndOf::Row
                        };
                        self.ask_content_end(within, ext);
                        Consumed::Yes
                    }
                    // Escape clears the marching-ants clipboard marquee (`trame-clipboard`),
                    // if any; otherwise it is not ours.
                    Key::Escape if self.state.clipboard_anchor.take().is_some() => {
                        self.cut_pending = None;
                        self.edit_dirty = true;
                        Consumed::Yes
                    }
                    // Shift+Delete is Cut: don't consume it, so the browser fires
                    // the native `cut` clipboard event the host services (`trame-clipboard`).
                    Key::Delete if mods.contains(ModifierKeys::SHIFT) => Consumed::No,
                    // Delete / Backspace clear the active cell.
                    Key::Delete | Key::Backspace => {
                        self.clear_active_cell();
                        Consumed::Yes
                    }
                    // F2 opens an editor on the cell's current text.
                    Key::F(FunctionKey::F2) => {
                        self.begin_edit_on_content();
                        Consumed::Yes
                    }
                    // The context-menu key, alone or with Shift, and `Shift+F10`
                    // open the grid menu at the active cell (`TRAME-UI-188`). A
                    // plain `F10` stays the browser's, as on a Toile board.
                    Key::ContextMenu
                        if matches!(*mods, ModifierKeys::NONE | ModifierKeys::SHIFT) =>
                    {
                        self.open_menu_from_keys();
                        Consumed::Yes
                    }
                    Key::F(FunctionKey::F10) if *mods == ModifierKeys::SHIFT => {
                        self.open_menu_from_keys();
                        Consumed::Yes
                    }
                    // Debug HUD text toggle, moved behind Alt so plain letters type.
                    Key::Char(KeyChar::T) if mods.contains(ModifierKeys::ALT) => {
                        self.text_pass = match self.text_pass {
                            TextPass::Shapes => TextPass::WithText,
                            TextPass::WithText => TextPass::Shapes,
                        };
                        self.needs_full = true;
                        Consumed::Yes
                    }
                    // Let plain printable keys fall through (no preventDefault) so
                    // the focused textarea receives them and emits an `input` ->
                    // `Text`. Command chords (Ctrl/Cmd+X) likewise fall through to
                    // the chrome keymap.
                    _ => Consumed::No,
                }
            }
            _ => Consumed::No,
        }
    }

    /// Pan the viewport from a wheel / two-finger touchpad scroll. Pixel deltas
    /// (touchpad, modern mice) accumulate sub-cell residue across events; line
    /// and page deltas are read as pixels first (`KINETIC-015`).
    /// Answers `Consumed::Yes` when it pans, so the page itself doesn't scroll.
    pub(crate) fn handle_wheel(
        &mut self,
        delta: ambre_canvas::WheelDelta,
        mods: Flags<ModifierKeys>,
    ) -> Consumed {
        // `Ctrl` with the wheel, and a trackpad pinch the browser reports so,
        // zoom the grid about the pointer and scroll nothing (`ZOOM-004`,
        // `TRAME-UI-146`).
        if mods.contains(ModifierKeys::PRIMARY) {
            let line = ambre_core::Vector::new(ambre_canvas::WHEEL_LINE, ambre_canvas::WHEEL_LINE);
            let page = self.state.canvas_height.view_length().css_length();
            let dy = delta.to_px(line, ambre_core::Vector::new(page, page)).dy;
            let asked = self.state.zoom_engine().wheeled(dy);
            let at = self.pointer.unwrap_or_else(|| {
                ambre_core::Point::new(
                    self.state.canvas_width.view_length() / 2.0,
                    self.state.canvas_height.view_length() / 2.0,
                )
            });
            self.zoom_about(asked, at);
            return Consumed::Yes;
        }
        let outcome = self.scroll.wheel(&mut self.state, delta, self.clock.now());
        self.note_scroll(outcome);
        Consumed::Yes
    }

    /// Queue the viewport request a pan owes. Returns the outcome unchanged.
    fn note_scroll(&mut self, outcome: ScrollOutcome) -> ScrollOutcome {
        if matches!(outcome, ScrollOutcome::Moved) {
            self.viewport_changed = true;
            self.pending_viewport
                .coalesce(self.state.scroll_viewport_cmd());
        }
        outcome
    }

    /// Advance the kinetic motion by one frame, from `update`.
    pub(crate) fn step_momentum(&mut self) {
        let outcome = self.scroll.tick(&mut self.state, self.clock.now());
        self.note_scroll(outcome);
    }

    /// Grow the held selection or fill preview to the cell the drag points
    /// at, the nearest edge cell once it leaves the cell area.
    fn follow_drag(&mut self) {
        let Some(point) = self.drag_point else {
            return;
        };
        let Some(at) = self.state.drag_cell_at(point) else {
            return;
        };
        if self.drags_a_reference() {
            self.follow_pick();
        } else if let Some((src, block)) = self.fill_drag {
            self.state.fill_preview = Some(fill_dest(src, at, block));
            self.edit_dirty = true; // repaint the preview outline.
        } else if self.selecting_drag {
            self.extend_cell(at);
        }
    }

    /// Scroll a selection or fill drag held at an edge, once a frame
    /// (`KINETIC-007`). The first tick only starts the clock.
    pub(crate) fn step_edge_scroll(&mut self) {
        let held = self.selecting_drag || self.fill_drag.is_some() || self.drags_a_reference();
        let speed = self
            .drag_point
            .filter(|_| held)
            .map(|at| self.state.edge_scroll_speed(at));
        let outcome = self.scroll.edge(&mut self.state, speed, self.clock.now());
        if matches!(self.note_scroll(outcome), ScrollOutcome::Moved) {
            self.follow_drag();
        }
    }

    /// A finger went down on the grid. It stops any motion left
    /// (`KINETIC-006`).
    pub fn touch_down(&mut self, at: Point<Px<View>>, now: Instant<PageLoad>) {
        // A finger on the selected chart takes it, and any other one scrolls
        // the sheet (`TRAME-UI-322`).
        if self.hold_floating(at).is_yes() || self.hold_reference(at).is_yes() {
            return;
        }
        self.scroll.press(at, now);
    }

    /// A finger moved: past the tap slop the grid follows it, cell by cell.
    pub fn touch_move(&mut self, at: Point<Px<View>>, now: Instant<PageLoad>) {
        if self.state.floating.drag().is_some() || self.drags_a_reference() {
            let _ = self.handle_input(&InputEvent::PointerMove { at });
            return;
        }
        let outcome = self.scroll.pan(&mut self.state, at, now);
        self.note_scroll(outcome);
    }

    /// A finger lifted. A pan released with speed keeps moving; a tap is a
    /// click where it landed.
    pub fn touch_up(&mut self, now: Instant<PageLoad>) {
        if self.state.floating.drag().is_some() {
            self.drop_floating(None);
            return;
        }
        if self.drags_a_reference() {
            self.drop_reference();
            return;
        }
        if let Release::Tap { at } = self.scroll.release(now) {
            for ev in [
                InputEvent::PointerDown {
                    at,
                    button: PointerButton::Primary,
                    mods: ModifierKeys::NONE,
                },
                InputEvent::PointerUp {
                    at,
                    button: PointerButton::Primary,
                    mods: ModifierKeys::NONE,
                },
            ] {
                // The tap already took the finger, so the click it replays
                // answers nothing of its own.
                let _ = self.handle_input(&ev);
            }
        }
    }

    /// The browser cancelled the finger: no click and no flick
    /// (`KINETIC-010`).
    pub fn touch_cancel(&mut self) {
        self.state.floating.hold(None);
        self.data_dirty = true;
        self.drop_reference();
        self.scroll.cancel();
    }

    /// Raise the intent that opens the values of the active list cell, at the
    /// bottom-left corner of the cell, where the dropdown opens. `No` when no
    /// arrow shows: the key then does what it does on any cell.
    pub(crate) fn open_cell_list(&self) -> Consumed {
        if self.state.list_button_rect().is_none() {
            return Consumed::No;
        }
        let cell = self
            .state
            .active_merge_rect()
            .or_else(|| self.state.cell_pixel_rect(self.state.active_cell()));
        let Some(cell) = cell else {
            return Consumed::No;
        };
        self.list_open
            .publish(view_point(ambre_draw::Point::new(cell.x0, cell.y1)));
        Consumed::Yes
    }
}
