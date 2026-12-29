//! The inline text editor of a note, a frame title or a caption
//! (`toile-text-editing`).

use super::*;
use crate::message::TextEdit;
use crate::ui::style::StyleModel;
use crate::ui::walk::TEXT_PAD;
use ambre_canvas::TextLength as _;
use ambre_core::{Flag as _, StepDirection};

impl ToileView {
    // -- Inline text editor (`toile-text-editing`) -----------------------------

    /// Find an element by id, in the selection's whole data first (off-screen
    /// included) and then the culled set. The editor and the single-selection
    /// shortcuts read the selection data, which survives a pan off screen
    /// (`TOILE-UI-070`, `TOILE-UI-210`).
    pub(super) fn find_element(&self, id: &Id<Element>) -> Option<&DisplayElement> {
        self.selection_data
            .iter()
            .find(|e| &e.id == id)
            .or_else(|| {
                self.display.nodes.iter().find_map(|n| match n {
                    DisplayNode::Element(e) if &e.id == id => Some(e),
                    _ => None,
                })
            })
    }

    /// Optimistically set an element's body text in the local display. The
    /// static render then matches a just-committed value before the model
    /// round-trip delivers a fresh viewport (avoids a one-frame flash of the
    /// old body, `toile-text-editing`). The displayed body may carry a peer's
    /// edit since the editor opened on `base`. So the echo is the merge Logic
    /// computes, and those words stay on screen (`TOILE-UI-382`).
    fn patch_element_text(&mut self, id: &Id<Element>, base: &Body, text: &Body) {
        if let Some(DisplayNode::Element(e)) = self
            .display
            .nodes
            .iter_mut()
            .find(|n| matches!(n, DisplayNode::Element(e) if &e.id == id))
            && let Some(t) = e.geom.body_mut()
        {
            *t = merge_body(base, t, text).0;
        }
    }

    /// The text origin (top-left screen corner + padding) and wrap width in
    /// screen pixels of a world box. Also its full screen rect, for hit tests.
    fn edit_geometry_of(
        &self,
        world: Rect,
        inset: Px<ambre_core::Board>,
    ) -> (Point, Px<View>, Rect) {
        let sb = world_rect_to_screen(world, &self.cam);
        let pad = InlineEditor::pad(self.cam.zoom, inset).get();
        let origin = Point::new(sb.x0 + pad, sb.y0 + pad);
        let wrap_w = Px::<View>::new((sb.width() - 2.0 * pad).max(1.0) as f32);
        (origin, wrap_w, sb)
    }

    /// The edited element's text origin, wrap width and screen rect, inside
    /// the inset its body takes (`TOILE-UI-457`).
    fn edit_geometry(&self, e: &DisplayElement) -> (Point, Px<View>, Rect) {
        let inset = super::walk::TextHost::of(e.kind).map_or(TEXT_PAD, |h| h.inset());
        self.edit_geometry_of(e.bounds, inset)
    }

    /// A displayed connector by id (linear over the culled set, like
    /// [`find_element`](Self::find_element)).
    fn find_connector(&self, id: &Id<Connector>) -> Option<&DisplayConnector> {
        self.display.nodes.iter().find_map(|n| match n {
            DisplayNode::Connector(c) if &c.id == id => Some(c),
            _ => None,
        })
    }

    /// The screen geometry the active editor writes into, plus the rotation its
    /// overlay rides. An element's box carries the element's angle; a connector
    /// caption's box is the arrow's mid-arc box and never rotates
    /// (`toile-connectors`). `None` when the target has left the culled set.
    fn edit_target_geometry(&self) -> Option<(Point, Px<View>, Rect, ambre_core::Radians)> {
        match self.editor.as_ref()?.target() {
            EditTarget::Element(id) => {
                let e = self.find_element(id)?;
                let (origin, wrap_w, sb) = self.edit_geometry(e);
                let origin = Point::new(origin.x, origin.y + self.edit_drop.get().get());
                // Rotation from the element's own transform, not the culled
                // display, so a pan off screen keeps the editor open
                // (`TOILE-UI-210`).
                let c = e.transform.as_coeffs();
                let rot = ambre_core::Radians::new(c[1].atan2(c[0]));
                Some((origin, wrap_w, sb, rot))
            }
            EditTarget::ConnectorLabel(id) => {
                // A culled arrow is still on the board: the caption keeps the
                // box it last read, until the board says the arrow is gone
                // (`TOILE-UI-386`).
                let live = self
                    .find_connector(id)
                    .and_then(|c| label::label_rect(&c.path));
                if live.is_some() {
                    self.edit_caption_box.set(live);
                }
                let world = live.or(self.edit_caption_box.get())?;
                let (origin, wrap_w, sb) = self.edit_geometry_of(world, TEXT_PAD);
                Some((origin, wrap_w, sb, ambre_core::Radians::ZERO))
            }
            // The title band is screen space, and the editor takes world
            // coordinates, so the band is projected back through the camera
            // (`TOILE-261`). Padding rides outside it, so the caret sits where
            // the painted glyphs did.
            EditTarget::FrameTitle(id) => {
                // A culled frame is still on the board: the editor reads it
                // from its own fetch, until the board says it is gone
                // (`TOILE-UI-390`).
                let e = self
                    .find_element(id)
                    .or_else(|| self.edit_frame.as_ref().filter(|e| &e.id == id))?;
                let band = self.frame_title_band(e)?;
                let pad = InlineEditor::pad(self.cam.zoom, TEXT_PAD).get();
                let s2w = self.cam.screen_to_world();
                let world = Rect::from_points(
                    s2w * Point::new(band.x0 - pad, band.y0 - pad),
                    s2w * Point::new(band.x1 + pad, band.y1 + pad),
                );
                let (origin, wrap_w, sb) = self.edit_geometry_of(world, TEXT_PAD);
                Some((origin, wrap_w, sb, ambre_core::Radians::ZERO))
            }
        }
    }

    /// The screen-space band a frame's title occupies, or a band of the same
    /// shape when it carries none. An editor has to open on a frame the user is
    /// naming for the first time (`TOILE-261`).
    /// `None` only if the placeholder label were ever empty.
    fn frame_title_band(&self, e: &DisplayElement) -> Option<Rect> {
        let title = match &e.geom {
            DisplayGeom::Frame(t) => t.as_str(),
            _ => "",
        };
        let shown = render::frame_title_label(title);
        crate::ui::slide_badge::frame_band(&self.display, e, &self.cam, shown)
    }

    /// Optimistically set a frame's title in the local display, so the band
    /// does not flash its previous name before the round trip returns.
    fn patch_frame_title(&mut self, id: &Id<Element>, title: &str) {
        if let Some(DisplayNode::Element(e)) = self
            .display
            .nodes
            .iter_mut()
            .find(|n| matches!(n, DisplayNode::Element(e) if &e.id == id))
            && let DisplayGeom::Frame(t) = &mut e.geom
        {
            *t = title.trim().to_owned();
        }
    }

    /// Optimistically set a connector's caption in the local display, the
    /// counterpart of [`patch_element_text`](Self::patch_element_text), and
    /// merged the same way (`TOILE-UI-382`).
    fn patch_connector_label(&mut self, id: &Id<Connector>, base: &str, text: &str) {
        if let Some(DisplayNode::Connector(c)) = self
            .display
            .nodes
            .iter_mut()
            .find(|n| matches!(n, DisplayNode::Connector(c) if &c.id == id))
        {
            c.label = merge_text(base, &c.label, text);
        }
    }

    /// Open the inline editor on a connector's caption (`toile-connectors`).
    /// No-op for an arrow that is not on screen.
    pub(super) fn open_label_editor(&mut self, id: Id<Connector>) {
        if !self.outbox.ask_write(self.document_id) {
            return;
        }
        let Some(c) = self.find_connector(&id) else {
            return;
        };
        let text = c.label.clone();
        self.edit_caption_box.set(label::label_rect(&c.path));
        self.editor = Some(InlineEditor::open_label(id, &text, self.theme.palette()));
        // A caption is not an element: nothing is selected while it is edited,
        // and the previous selection would otherwise take the next Delete.
        self.selection.clear();
        self.edit_closing = false;
        self.edit_pointer_down = false;
        self.edit_dirty = true;
        self.needs_full = true;
        self.text_input.clear();
        self.text_input.focus();
    }

    /// Open the inline editor on a frame's title (`TOILE-261`). No-op for a
    /// frame that has left the culled set.
    pub(super) fn open_frame_title_editor(&mut self, id: Id<Element>) {
        if !self.outbox.ask_write(self.document_id) {
            return;
        }
        let Some(e) = self.find_element(&id) else {
            return;
        };
        let DisplayGeom::Frame(title) = &e.geom else {
            return;
        };
        let title = title.clone();
        let frame = e.clone();
        self.edit_frame = Some(frame);
        // The selection is cleared below, so the frame is fetched on its own.
        // The answer outlives a pan, and names a frame a peer deleted
        // (`TOILE-UI-390`).
        self.send_edit(ToileCommand::RequestSelectionData {
            ids: vec![id.clone()],
        });
        // The band is a screen size, and the editor's own size is world units
        // scaled by the zoom at paint. Dividing here opens the edited text at
        // the size the band reads today. A zoom during the edit then drifts,
        // which `toile-frames` section 6 records.
        let base_size = render::FRAME_TITLE_HEIGHT.unzoomed(self.cam.zoom.text_zoom());
        self.editor = Some(InlineEditor::open_frame_title(
            id,
            &title,
            base_size,
            self.theme.palette(),
        ));
        // A title is not the frame: nothing is selected while it is edited, so
        // the next Delete cannot take the frame the user is naming.
        self.selection.clear();
        self.edit_closing = false;
        self.edit_pointer_down = false;
        self.edit_dirty = true;
        self.needs_full = true;
        self.text_input.clear();
        self.text_input.focus();
    }

    /// Run the command a chord of the panel names, as a press of its row
    /// does (`CHROME-345`).
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn run_chord(&mut self, id: ambre_core::StaticKey<ambre_core::Commands>) {
        self.apply_menu_command(id);
    }
    #[cfg(not(any(test, target_arch = "wasm32")))]
    pub(super) fn run_chord(&mut self, _id: ambre_core::StaticKey<ambre_core::Commands>) {}

    /// Open the inline editor on the lone selected note or text, its body
    /// kept, or on the caption of the lone selected arrow. Answers whether an editor opened (`CHROME-338`).
    pub(super) fn edit_text(&mut self) -> bool {
        if let Some(arrow) = super::super::arrow::lone(&self.selection, &self.arrows).cloned() {
            self.open_label_editor(arrow);
            return true;
        }
        let Some(id) = self.single_editable_selection() else {
            return false;
        };
        self.open_editor(id);
        self.needs_full = true;
        true
    }

    /// The single selected Sticky / Text element, if the selection is exactly one
    /// such element (the target of type-to-edit, `toile-text-editing`). `None` for
    /// an empty, multi, or non-text selection.
    ///
    /// A locked element is none: it refuses the write, so its editor would
    /// lose what the user types (`TOILE-UI-542`).
    pub(super) fn single_editable_selection(&self) -> Option<Id<Element>> {
        let [id] = self.selection.as_slice() else {
            return None;
        };
        self.find_element(id)
            .filter(|e| e.kind.carries_body() && !e.locked.is_locked())
            .map(|_| id.clone())
    }

    /// The element a character key opens for typing (`TOILE-UI-060`). None
    /// while a select-all is about to replace the selection.
    pub(super) fn types_into(&self) -> Option<Id<Element>> {
        if self.awaits_select_all() {
            return None;
        }
        self.single_editable_selection()
    }

    /// Open the inline editor on a note, a text or a shape with an area
    /// (`toile-text-editing`, `TOILE-UI-184`). No-op for any other kind or an
    /// unknown id.
    pub(super) fn open_editor(&mut self, id: Id<Element>) {
        if !self.outbox.ask_write(self.document_id) {
            return;
        }
        let editor = {
            let Some(e) = self.find_element(&id) else {
                return;
            };
            let Some(host) = super::walk::TextHost::of(e.kind) else {
                return;
            };
            let body = e.geom.body().cloned().unwrap_or_default();
            InlineEditor::open(e, body, self.theme.palette(), host)
        };
        self.editor = Some(editor);
        self.edit_drop.set(Px::ZERO);
        // The edited element is the selection, so leaving edit (Escape) leaves it
        // selected (`toile-text-editing`, feedback) and the style/float chrome
        // tracks it.
        self.selection = vec![id];
        self.edit_closing = false;
        self.edit_pointer_down = false;
        self.edit_dirty = true;
        // Suppress the element's static text in the content pass while editing.
        self.needs_full = true;
        self.text_input.clear();
        self.text_input.focus();
    }

    /// Close an editor whose element or frame the selection answer reports
    /// missing (`TOILE-UI-387`). The body editor is the selection, so the
    /// refetch a board change triggers covers it. A title editor clears the
    /// selection and refetches its frame on its own (`TOILE-UI-390`).
    pub(super) fn drop_lost_editor(&mut self, missing: &[Id<Element>]) {
        if self
            .editor
            .as_ref()
            .and_then(|ed| ed.target().element().or(ed.target().frame_title()))
            .is_some_and(|id| missing.contains(id))
        {
            self.close_lost_editor();
        }
    }

    /// Close a caption editor whose arrow the board lost (`TOILE-UI-388`).
    /// The board names the arrows it lost, so one panned out of the frame
    /// keeps its editor (`TOILE-UI-386`).
    pub(super) fn drop_lost_caption_editor(&mut self, gone: &[Id<Connector>]) {
        if self
            .editor
            .as_ref()
            .and_then(|ed| ed.target().connector())
            .is_some_and(|c| gone.contains(c))
        {
            self.close_lost_editor();
        }
    }

    /// Close the editor with no write, and have the shell say why. The
    /// deferred close would name a target the board lost, and the typed text
    /// would vanish in silence.
    fn close_lost_editor(&mut self) {
        self.editor = None;
        self.edit_closing = false;
        self.edit_pointer_down = false;
        // Repaint content: the static pass no longer suppresses a body.
        self.needs_full = true;
        self.notices.publish(ambre_commands::shown(&EDIT_LOST));
    }

    /// Tell the user when the board refuses the editor's last write because
    /// its target is gone (`TOILE-UI-389`). This catches what the two drops
    /// above cannot see: a title, or a delete that lands before the first
    /// selection answer. It speaks once per write.
    pub(super) fn notice_refused_edit(&mut self, error: &ToileError) {
        let named = match (&self.edit_written, error) {
            (
                Some(EditTarget::Element(id) | EditTarget::FrameTitle(id)),
                ToileError::NoSuchElement(gone),
            ) => id == gone,
            (Some(EditTarget::ConnectorLabel(id)), ToileError::NoSuchConnector(gone)) => id == gone,
            _ => false,
        };
        if named {
            self.edit_written = None;
            self.notices.publish(ambre_commands::shown(&EDIT_LOST));
        }
    }

    /// Request a deferred commit + close: the buffer is written back as `SetText`
    /// on the next paint (after a final intent flush).
    pub(super) fn request_close_editor(&mut self) {
        if self.editor.is_some() {
            self.edit_closing = true;
            self.edit_dirty = true;
        }
    }

    /// Map a screen point into the edited element's local editor frame. `None`
    /// when the point falls outside the element, where a click closes the edit.
    fn edit_local_point(&self, screen: Point) -> Option<Point> {
        let (origin, _w, sb, rot) = self.edit_target_geometry()?;
        // Unrotate the pointer about the element center into its axis-aligned
        // frame, so clicks land on the rotated in-edit text. This mirrors the
        // overlay rotation in `drive_editor` (`toile-text-editing`).
        let p = if rot != ambre_core::Radians::ZERO {
            render::rotate_about(sb.center(), -rot) * screen
        } else {
            screen
        };
        sb.contains(p)
            .then(|| Point::new(p.x - origin.x, p.y - origin.y))
    }

    /// Route an input event to the active editor. Returns `Some(consumed)` when
    /// the editor decides the event's fate, or `None` to let normal handling run
    /// (chords like Ctrl+Z, wheel pan/zoom keep working while editing).
    pub(super) fn edit_input(&mut self, ev: &InputEvent) -> Option<Consumed> {
        match ev {
            InputEvent::Text { text } => {
                self.push_intent(EditIntent::Insert(text.clone()));
                Some(Consumed::Yes)
            }
            InputEvent::CompositionUpdate { text } => {
                self.push_intent(EditIntent::Compose(text.clone()));
                Some(Consumed::Yes)
            }
            InputEvent::CompositionEnd { text } => {
                self.push_intent(EditIntent::ComposeEnd(text.clone()));
                Some(Consumed::Yes)
            }
            InputEvent::Key { key, mods } => Some(self.edit_key(*key, *mods)),
            // The editor holds no key across frames, so a release means nothing
            // to it. Normal handling runs, where the board lowers its pan flag.
            InputEvent::KeyUp { .. } => None,
            InputEvent::PointerDown { at, .. } => {
                self.last_pointer = on_screen(*at);
                match self.edit_local_point(self.last_pointer) {
                    Some(local) => {
                        self.push_intent(EditIntent::PointerDown(doc_point(local)));
                        self.edit_pointer_down = true;
                    }
                    None => self.request_close_editor(),
                }
                Some(Consumed::Yes)
            }
            InputEvent::PointerMove { at } => {
                self.last_pointer = on_screen(*at);
                if self.edit_pointer_down
                    && let Some(local) = self.edit_local_point(self.last_pointer)
                {
                    self.push_intent(EditIntent::PointerDrag(doc_point(local)));
                    return Some(Consumed::Yes);
                }
                Some(Consumed::yes_if(self.edit_pointer_down))
            }
            InputEvent::PointerUp { .. } => {
                let was = self.edit_pointer_down;
                self.edit_pointer_down = false;
                Some(Consumed::yes_if(was))
            }
            InputEvent::DoubleClick { at } => {
                match self.edit_local_point(on_screen(*at)) {
                    Some(local) => self.push_intent(EditIntent::WordAt(doc_point(local))),
                    None => self.request_close_editor(),
                }
                Some(Consumed::Yes)
            }
            // Wheel pans/zooms the board under the editor (it follows the element
            // each paint); let the normal handler run. A dropped file is the
            // board's, not the text's: the same fall-through.
            InputEvent::Wheel { .. } | InputEvent::PointerLeave => None,
        }
    }

    /// Editing key map. Answers `Consumed::Yes` for a key it takes (host
    /// `preventDefault`). A character key is left, so the browser still emits
    /// the `input` event that lands as `InputEvent::Text` (the insertion).
    fn edit_key(&mut self, key: Key, mods: Flags<ModifierKeys>) -> Consumed {
        let cmd = mods.contains(ModifierKeys::PRIMARY);
        let shift = mods.contains(ModifierKeys::SHIFT);
        let word = cmd || mods.contains(ModifierKeys::ALT);
        // Ctrl+A selects all inside the editor.
        if cmd {
            match key {
                // By word, below (`TOILE-UI-595`).
                Key::ArrowLeft | Key::ArrowRight | Key::Backspace | Key::Delete => {}
                Key::Char(KeyChar::A) => {
                    self.push_intent(EditIntent::SelectAll);
                    return Consumed::Yes;
                }
                Key::Char(letter @ (KeyChar::B | KeyChar::I | KeyChar::U)) => {
                    self.switch_look(letter);
                    return Consumed::Yes;
                }
                Key::Char(KeyChar::X) if shift => {
                    self.switch_look(KeyChar::X);
                    return Consumed::Yes;
                }
                // Other chords (Ctrl+Z/C/X/V...) are not editor actions: let the
                // board handler / native clipboard have them.
                _ => return Consumed::No,
            }
        }
        let stride = ambre_canvas::Stride::word_if(word);
        match key {
            Key::Escape => self.request_close_editor(),
            Key::Enter => self.push_intent(EditIntent::Newline),
            Key::Backspace if word => {
                self.push_intent(EditIntent::EraseWord(StepDirection::Backward))
            }
            Key::Delete if word => self.push_intent(EditIntent::EraseWord(StepDirection::Forward)),
            Key::Backspace => self.push_intent(EditIntent::Backspace),
            Key::Delete => self.push_intent(EditIntent::Delete),
            Key::ArrowLeft => self.push_intent(EditIntent::Left {
                select: ambre_canvas::Extend::select_if(shift),
                word: stride,
            }),
            Key::ArrowRight => self.push_intent(EditIntent::Right {
                select: ambre_canvas::Extend::select_if(shift),
                word: stride,
            }),
            Key::ArrowUp => self.push_intent(EditIntent::Up {
                select: ambre_canvas::Extend::select_if(shift),
            }),
            Key::ArrowDown => self.push_intent(EditIntent::Down {
                select: ambre_canvas::Extend::select_if(shift),
            }),
            Key::Home => self.push_intent(EditIntent::LineStart {
                select: ambre_canvas::Extend::select_if(shift),
            }),
            Key::End => self.push_intent(EditIntent::LineEnd {
                select: ambre_canvas::Extend::select_if(shift),
            }),
            // `Tab` moves the level of an item (`TOILE-UI-507`). Elsewhere it
            // is the key of the page, which moves the focus on.
            Key::Tab if self.editor.as_ref().is_some_and(InlineEditor::in_list) => {
                self.format_edit(TextEdit::Level(if shift {
                    StepDirection::Backward
                } else {
                    StepDirection::Forward
                }));
            }
            // A character key: do NOT consume, so the textarea emits `input` and
            // the char arrives as `InputEvent::Text`. Leaving it also skips
            // the board shortcut handler (guarded by `editor.is_some()`).
            _ => return Consumed::No,
        }
        Consumed::Yes
    }

    /// Switch the look a chord names, on the letters selected or on the next
    /// one typed (`TOILE-UI-065`). A look only some of the letters have is
    /// set on all of them.
    fn switch_look(&mut self, letter: KeyChar) {
        let Some(StyleModel { base, mixed, .. }) = self.edited_model() else {
            return;
        };
        let font = &base.font;
        self.format_edit(match letter {
            KeyChar::B => TextEdit::Weight(ambre_core::Weight::from_bool(
                mixed.bold.is_mixed() || !font.weight.is_bold(),
            )),
            KeyChar::I => TextEdit::Slant(ambre_core::Slant::from_bool(
                mixed.italic.is_mixed() || !font.italic.as_bool(),
            )),
            KeyChar::U => TextEdit::Underline(ambre_core::Underline::from_bool(
                mixed.underline.is_mixed() || !font.underline.as_bool(),
            )),
            _ => TextEdit::Strike(ambre_core::Strikethrough::from_bool(
                mixed.strikethrough.is_mixed() || !font.strikethrough.as_bool(),
            )),
        });
    }

    /// What the controls show for the text under edit (`TOILE-UI-513`), or
    /// `None` when no text with a look is.
    pub(super) fn edited_model(&self) -> Option<StyleModel> {
        let editor = self.editor.as_ref()?;
        editor.style_model(self.find_element(editor.target().element()?)?)
    }

    /// Queue a change of the look of the text under edit.
    pub(super) fn format_edit(&mut self, edit: TextEdit) {
        if let Some(ed) = self.editor.as_mut() {
            ed.format(edit);
            self.edit_dirty = true;
        }
    }

    /// Queue an editor intent and mark the overlay dirty.
    pub(super) fn push_intent(&mut self, intent: EditIntent) {
        if let Some(ed) = self.editor.as_mut() {
            ed.push(intent);
            self.edit_dirty = true;
        }
    }

    /// Flush queued intents, render the editor, and perform a deferred commit +
    /// close. Runs in the paint pass, where `font_cx` is available. Returns the
    /// id currently under edit (for content-pass text suppression).
    pub(super) fn drive_editor<S: ambre_draw::DrawSurface>(
        &mut self,
        surface: &mut S,
        walk: BoardWalk<'_>,
    ) {
        self.caret_drawn = None;
        let Some(target) = self.editor.as_ref().map(|ed| ed.target().clone()) else {
            return;
        };
        let BoardWalk {
            font_cx,
            text_cache,
        } = walk;
        // Resolve the edited target's screen geometry (may have scrolled out).
        let geom = self.edit_target_geometry();

        match geom {
            Some((origin, wrap_w, sb, rot)) => {
                let zoom = self.cam.zoom;
                let palette = self.theme.palette();
                // Blink the caret on a ~1-second cycle so it visibly signals "you can
                // type here" (`toile-text-editing`). `editor.is_some()` keeps the
                // overlay redrawing every frame, so the toggle animates.
                let caret_on = (self.frame_now.since_epoch() / CARET_BLINK_PERIOD) as i64 % 2 == 0;
                // A note body takes the size the board would draw its
                // buffer at, once this frame's keys are in (`TOILE-UI-449`).
                // A new size lays the buffer out once more, through the same
                // flush, so the frame shows the body at its fitted size.
                // The guard above found an editor, and nothing since closed
                // it. The second pass pins the size it found, so it ends.
                loop {
                    let Some(ed) = self.editor.as_mut() else {
                        return;
                    };
                    ed.flush(font_cx, wrap_w, zoom);
                    let fitted = target
                        .element()
                        .and_then(|id| self.find_element(id))
                        .and_then(|e| {
                            let host = super::walk::TextHost::of(e.kind)?;
                            let ed = self.editor.as_ref()?;
                            let composed = ed.composed();
                            let body = composed.as_ref().unwrap_or(ed.body());
                            Some(super::walk::fitted_body_size(
                                BoardWalk {
                                    font_cx: &mut *font_cx,
                                    text_cache: &mut *text_cache,
                                },
                                body,
                                host,
                                &e.style,
                                e.bounds,
                            ))
                        });
                    let repin = match (fitted, self.editor.as_mut()) {
                        (Some(size), Some(ed)) => ed.pin_base_size(size),
                        _ => crate::ui::edit::Repin::Same,
                    };
                    if repin == crate::ui::edit::Repin::Same {
                        break;
                    }
                }
                // A body drops in its box as the board draws it, and the drop
                // follows the lines typed (`TOILE-UI-443`, `TOILE-UI-504`).
                let shown = target.element().and_then(|id| self.find_element(id));
                let place = shown.and_then(|e| e.style.place);
                let host = shown.and_then(|e| super::walk::TextHost::of(e.kind));
                let pad = InlineEditor::pad(zoom, host.map_or(TEXT_PAD, |h| h.inset())).get();
                let drop = match (
                    host,
                    self.editor.as_ref().and_then(InlineEditor::layout_height),
                ) {
                    (Some(host), Some(laid)) => super::walk::body_drop(
                        host,
                        place,
                        Px::<ambre_core::Surface>::new(sb.height() - 2.0 * pad),
                        Px::<ambre_core::Surface>::new(f64::from(laid.get())),
                    ),
                    _ => Px::ZERO,
                };
                let origin =
                    Point::new(origin.x, origin.y - self.edit_drop.get().get() + drop.get());
                self.edit_drop.set(drop);
                let Some(ed) = self.editor.as_mut() else {
                    return;
                };
                // Always paint the body -- including the closing frame. The
                // content pass already ran this frame with the element's static
                // text suppressed, the editor being still live. Skipping the
                // overlay here would leave one blank frame before the static text
                // returns next frame. Painting the committed text bridges that
                // gap. The caret + IME anchor are for active editing only, so they
                // are gated off while closing.
                let rotated = rot != ambre_core::Radians::ZERO;
                if rotated {
                    surface.push_transform(render::rotate_about(sb.center(), rot));
                }
                // A caption is edited over whatever the arrow crosses, so the
                // box gets the same plate the static caption paints. That plate
                // is at its full width, which is also the wrap width being
                // typed into (`toile-connectors`).
                if target.connector().is_some() {
                    render::paint_label_plate(surface, sb, palette);
                }
                let caret = ambre_canvas::Caret::shown_if(caret_on && !self.edit_closing);
                ed.render(surface, origin, palette, caret);
                let markers = ed.markers();
                if let (Some((host, style)), false) = (ed.dressed(), markers.is_empty()) {
                    let zoom = zoom.text_zoom();
                    super::walk::paint_markers(
                        surface,
                        &mut BoardWalk {
                            font_cx: &mut *font_cx,
                            text_cache: &mut *text_cache,
                        },
                        &markers,
                        &super::walk::MarkerPen {
                            host: *host,
                            font: &style.font,
                            size: ed.style().base_size.zoomed(zoom).layout_units(),
                            run_size: &|size| {
                                let size: Px<ambre_core::Doc> = size.to_px();
                                size.zoomed(zoom).layout_units()
                            },
                            ink: ed.style().color,
                            opacity: style.opacity,
                            to_surface: ambre_draw::Affine::translate(origin.to_vec2()),
                        },
                    );
                }
                if rotated {
                    surface.pop_transform();
                }
                if !self.edit_closing
                    && let Some(caret) = ed.caret_local()
                {
                    // The editor's local caret, moved to the screen pixels the
                    // pipe wants, so the IME box anchors there (`CANVAS-032`).
                    let spot = ambre_draw::Rect::new(
                        origin.x + caret.x0,
                        origin.y + caret.y0,
                        origin.x + caret.x1,
                        origin.y + caret.y1,
                    );
                    let height =
                        ambre_core::Px::<ambre_core::View>::new(spot.height().max(1.0) as f32);
                    self.text_input.set_caret(view_point(spot.origin()), height);
                    self.caret_drawn = Some(spot);
                }
            }
            // Element gone/culled: commit whatever the last flush produced.
            None => self.edit_closing = true,
        }

        if self.edit_closing {
            let committed = self
                .editor
                .as_ref()
                .map(|ed| (ed.committed(), ed.opened().clone()));
            if let Some((Some(text), base)) = committed {
                // Optimistic local update: reflect the committed text in the
                // static pass immediately. Dropping the editor then does not
                // flash the pre-edit body for the frames before the CRDT
                // round-trip returns a fresh viewport (`toile-viewport`). The
                // incoming viewport carries the same text.
                self.edit_written = Some(target.clone());
                match target {
                    EditTarget::Element(id) => {
                        // A locked element's write is refused (`TOILE-033`). The
                        // local echo must not paint a body the write will refuse
                        // (`TOILE-UI-209`): the screen keeps the committed body.
                        // The base lets Logic keep a peer's edit that landed
                        // while the editor was open (`TOILE-UI-381`).
                        let locked = self
                            .find_element(&id)
                            .is_some_and(|e| e.locked == crate::message::LockState::Locked);
                        if !locked {
                            self.patch_element_text(&id, &base, &text);
                        }
                        self.send_edit(ToileCommand::SetText { id, base, text });
                    }
                    EditTarget::ConnectorLabel(id) => {
                        // The base keeps a peer's caption edit that landed
                        // while the editor was open (`TOILE-263`).
                        let (base, text) = (base.into_text(), text.into_text());
                        self.patch_connector_label(&id, &base, &text);
                        self.send_edit(ToileCommand::SetConnectorLabel { id, base, text });
                    }
                    // A title commits as a rename, and the engine trims it and
                    // refuses a no-op (`TOILE-249`, `TOILE-250`).
                    EditTarget::FrameTitle(id) => {
                        let text = text.into_text();
                        self.patch_frame_title(&id, &text);
                        self.send_edit(ToileCommand::RenameFrame {
                            frame: id,
                            name: text,
                        });
                    }
                }
            }
            self.editor = None;
            self.edit_closing = false;
            self.edit_pointer_down = false;
            // Repaint content so the element's static text returns.
            self.needs_full = true;
        }
    }
}
