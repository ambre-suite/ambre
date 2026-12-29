//! The input of the Prose view. A key, a press or typed text is translated
//! into a `ProseInput` and fed to the state. The clipboard and a drop take
//! the same path.

use super::*;

impl ProseView {
    /// The caret of a document that opens (`PROSE-UI-566`). A reader gets
    /// none: it would promise an edit the page refuses (`PROSE-UI-585`).
    pub fn start_caret(&mut self) {
        if self.outbox.right_to(self.document_id) == ambre_bus::WriteRight::Granted {
            self.state.start_caret();
            self.dirty = true;
        }
    }

    /// Whether a layout of the document stands on the page (`CHROME-673`).
    pub fn shows_content(&self) -> bool {
        self.state.layout_version > ambre_core::Seq::ZERO
    }

    /// Publish what the pointer shows at `at`, when it changed.
    pub(super) fn publish_cursor(&self, at: Option<Point<Px<View>>>) {
        let cursor = self.state.page_cursor(at);
        if self.annotations.cursor.get_untracked() != cursor {
            self.annotations.cursor.set(cursor);
        }
    }

    pub fn handle_input(&mut self, ev: &InputEvent) -> Consumed {
        // A press in the page gives the keyboard focus to the pipe, so the
        // next keystroke reaches the document (`ambre-spec-text-input.md`,
        // section 3). The canvas cannot take it, and the pipe takes no click.
        if matches!(ev, InputEvent::PointerDown { .. }) {
            self.text_input.focus();
        }
        // An edit waits in the outbox, so the page refuses input until it
        // drains (`BUS-016`). Consuming the event is what makes the refusal
        // visible, as on the board and the grid.
        if self.outbox.is_busy() {
            return Consumed::Yes;
        }
        self.take_asked();
        if let InputEvent::PointerMove { at } | InputEvent::PointerDown { at, .. } = ev {
            self.pointer = Some(*at);
            self.session.pointed = Some(*at);
        }
        if matches!(ev, InputEvent::PointerDown { .. }) {
            self.annotations
                .menu_kind
                .set(ambre_prose::chrome::MenuKind::Page);
        }
        match ev {
            // A wheel held with `Ctrl`, a trackpad pinch included, zooms about
            // the pointer (`ZOOM-003`, `ZOOM-004`, `PROSE-UI-128`).
            InputEvent::Wheel { delta, mods } if mods.contains(ModifierKeys::PRIMARY) => {
                let page = self.state.viewport.height.css_length();
                let line = ambre_core::Vector::new(ambre_draw::WHEEL_LINE, ambre_draw::WHEEL_LINE);
                let dy = delta.to_px(line, ambre_core::Vector::new(page, page)).dy;
                let asked = self.state.wheel_zoom(dy);
                let at = self.pointer.unwrap_or_else(|| {
                    let (width, height) = self.size;
                    Point::new(width / 2.0, height / 2.0)
                });
                if self.state.zoom_about(asked, at) == ambre_prose::ui::zoom::ZoomChange::Moved {
                    self.state.leave_hover();
                    self.publish_hover();
                    self.publish_toolbar();
                    self.dirty = true;
                }
                Consumed::Yes
            }
            InputEvent::Wheel { delta, .. } => {
                // A new scroll stops the motion a flick left, and a glide
                // may leave its own (`PROSE-UI-218`, `KINETIC-002`).
                let now = web_sys::window()
                    .and_then(|w| w.performance())
                    .map_or(self.now, |p| Instant::<PageLoad>::new(p.now()));
                self.state.wheel(*delta, now);
                // The text moved from under the pointer, and the bar with it
                // (`PROSE-UI-055`).
                self.state.leave_hover();
                self.publish_hover();
                self.publish_toolbar();
                self.dirty = true;
                Consumed::Yes
            }
            _ => {
                // A primary press places the caret alone (`PROSE-UI-248`). A
                // secondary press on an underlined word names it for the page
                // menu the browser's event opens next, and asks for its
                // suggestions (`PROSE-UI-464`).
                if let InputEvent::PointerDown { at, button, .. } = ev {
                    match button {
                        ambre_canvas::PointerButton::Primary => {
                            self.state.primary_press_spelling();
                        }
                        ambre_canvas::PointerButton::Secondary => {
                            // The menu of a picture or of a table of contents
                            // acts on the one under the pointer
                            // (`PROSE-UI-647`).
                            if self.state.focus_block_at(*at).is_yes() {
                                self.publish_toolbar();
                                self.dirty = true;
                            }
                            self.state.secondary_press_note(*at);
                            if let Some(command) = self.state.secondary_press_spelling(*at) {
                                send_edit(&mut self.outbox, self.document_id, command);
                            }
                        }
                        _ => {}
                    }
                    self.publish_hover();
                }
                if let InputEvent::PointerMove { at } = ev {
                    if self.state.hover(*at) {
                        self.publish_hover();
                    }
                    self.publish_cursor(Some(*at));
                }
                let Some(input) = self.translate(ev) else {
                    return Consumed::No;
                };
                // No layout stands yet, so the press hits nothing. Left to
                // the browser, it takes the focus back from the text field,
                // and the next letters reach nothing (`PROSE-UI-565`).
                if matches!(input, ProseInput::Press { .. }) && !self.shows_content() {
                    return Consumed::Yes;
                }
                if self.enter_picks(&input).is_yes() {
                    return Consumed::Yes;
                }
                // A typed character, Escape or a press on the page brings
                // back the sections of the caret after Page setup...
                // (`PROSE-UI-325`).
                if closes_page_setup(&input)
                    && self.annotations.page_setup.get_untracked()
                        == ambre_prose::ui::panel::PageSetup::Shown
                {
                    self.annotations
                        .page_setup
                        .set(ambre_prose::ui::panel::PageSetup::Closed);
                }
                // Typing hides the handle until the pointer moves.
                if matches!(input, ProseInput::Key { .. } | ProseInput::Text(_)) {
                    self.session.pointed = None;
                }
                let start = super::super::probe::now();
                let (outbox, document_id) = (&mut self.outbox, self.document_id);
                let session = &mut self.session;
                let mut sent = false;
                let mut send = |command| {
                    sent = true;
                    session.send(outbox, document_id, command)
                };
                let consumed = self.state.handle_input(&input, &mut send);
                // A key or typed text starts the three keystroke measures.
                if consumed.is_yes()
                    && matches!(input, ProseInput::Key { .. } | ProseInput::Text(_))
                {
                    let dispatch = if sent { Dispatch::Sent } else { Dispatch::Kept };
                    let echoed = self.probe.handled(
                        start,
                        super::super::probe::now(),
                        &self.state.draft,
                        dispatch,
                    );
                    self.timeline.record(echoed);
                }
                // The shell's one open-URL path takes the target
                // (`PROSE-UI-071`).
                if let Some(url) = self.state.followed.take() {
                    self.annotations.followed.set(Some(url));
                }
                // The shell opens the page menu where a menu key placed it
                // (`PROSE-UI-237`).
                if let Some(at) = self.state.menu_at.take() {
                    self.annotations.menu.set(Some(at));
                    // With the word the menu key or `F7` named, if any
                    // (`PROSE-UI-467`, `PROSE-UI-468`).
                    self.publish_hover();
                }
                self.busy_pub
                    .publish(BusyLevel::from_busy(self.outbox.is_busy()));
                self.publish_toolbar();
                self.dirty |= consumed.is_yes();
                consumed
            }
        }
    }

    /// The input a canvas event stands for, or `None` for one the view leaves
    /// to the host.
    fn translate(&self, ev: &InputEvent) -> Option<ProseInput> {
        Some(match ev {
            // Alt with a key is the browser's, but for the chords of the
            // Option key of a Mac (`PROSE-UI-740`).
            InputEvent::Key { key, mods }
                if !mods.contains(ModifierKeys::ALT)
                    || !matches!(
                        ambre_chrome::commands::text_chord(*key, *mods),
                        None | Some(ambre_chrome::commands::TextChord::Browser)
                    ) =>
            {
                ProseInput::Key {
                    key: ProseKey::from_key(*key, *mods)?,
                    mods: *mods,
                }
            }
            InputEvent::Text { text } => ProseInput::Text(text.clone()),
            InputEvent::CompositionUpdate { text } => ProseInput::Compose(text.clone()),
            InputEvent::CompositionEnd { text } => ProseInput::ComposeEnd(text.clone()),
            InputEvent::PointerDown {
                at,
                button: ambre_canvas::PointerButton::Primary,
                mods,
            } => ProseInput::Press {
                at: *at,
                // The host folds `Cmd` into `primary`; a press reads no Alt.
                mods: mods.without(ModifierKeys::ALT),
                now: self.now,
            },
            InputEvent::PointerMove { at } => ProseInput::Drag { at: *at },
            InputEvent::PointerUp {
                button: ambre_canvas::PointerButton::Primary,
                ..
            } => ProseInput::Release,
            _ => return None,
        })
    }

    /// One input the host builds itself rather than translates.
    fn feed(&mut self, input: &ProseInput) -> Consumed {
        if self.fatal || self.outbox.is_busy() {
            return Consumed::No;
        }
        self.take_asked();
        let consumed = self.give(input);
        self.publish_toolbar();
        // A key or a tap that moves the caret into a suggestion raises its
        // popover (`PROSE-UI-272`).
        self.publish_hover();
        consumed
    }

    /// Hand the state the command a control asked for. No event stands behind
    /// it, so nobody reads whether it was consumed.
    pub(super) fn ask(&mut self, input: &ProseInput) {
        let _ = self.give(input);
    }

    /// Hand the state one input. Every command the page sends for a control
    /// leaves here, so a structural one holds the inputs after it
    /// (`PROSE-UI-502`).
    fn give(&mut self, input: &ProseInput) -> Consumed {
        let (outbox, document_id) = (&mut self.outbox, self.document_id);
        let session = &mut self.session;
        let mut send = |command| session.send(outbox, document_id, command);
        let consumed = self.state.handle_input(input, &mut send);
        self.busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()));
        self.dirty |= consumed.is_yes();
        consumed
    }

    /// A copy or a cut: the Logic thread builds the payload of the whole
    /// selection, and a frame later [`poll_clipboard`](Self::poll_clipboard)
    /// hands it over (`PROSE-UI-040`, `PROSE-UI-041`). With nothing selected
    /// the browser keeps its default.
    pub fn clipboard_write(&mut self, write: ClipboardWrite) -> ambre_bus::CopyOutcome {
        if !self.state.copies_something() {
            return ambre_bus::CopyOutcome::Nothing;
        }
        if self.feed(&ProseInput::Copy(write)).is_yes() {
            ambre_bus::CopyOutcome::Deferred
        } else {
            ambre_bus::CopyOutcome::Nothing
        }
    }

    pub fn poll_clipboard(&mut self) -> Option<ambre_bus::ClipboardBlob> {
        self.state.poll_clipboard()
    }

    /// Which answer of its copy the last blob drained was.
    pub fn copy_turn(&self) -> ambre_bus::CopyTurn {
        self.state.copy_turn()
    }

    /// A paste of what the host read, or of the payload kept from the last
    /// copy while the clipboard is still that copy (`PROSE-UI-043`).
    pub fn paste_clipboard(&mut self, blob: ambre_bus::ClipboardBlob, source: PasteSource) {
        let input = self.state.paste_input(blob, source);
        let start = super::super::probe::now();
        if self.feed(&input).is_yes() {
            let echoed = self.probe.handled(
                start,
                super::super::probe::now(),
                &self.state.draft,
                Dispatch::Sent,
            );
            self.timeline.record(echoed);
        }
    }

    /// A finger on the canvas: a pan scrolls the column and a flick keeps it
    /// moving (`PROSE-UI-217`). A tap presses where it landed.
    pub fn touch(
        &mut self,
        phase: super::super::TouchPhase,
        at: Point<Px<View>>,
        now: Instant<PageLoad>,
    ) -> Consumed {
        if self.fatal {
            return Consumed::No;
        }
        match phase {
            super::super::TouchPhase::Down => self.state.touch_down(at, now),
            super::super::TouchPhase::Move => {
                if self.state.touch_move(at, now) {
                    self.state.leave_hover();
                    self.publish_hover();
                    self.publish_toolbar();
                    self.dirty = true;
                }
            }
            super::super::TouchPhase::Cancel => self.state.touch_cancel(),
            super::super::TouchPhase::Up => {
                // The finger is the view's, so the click a tap replays
                // answers nothing of its own. A tap on a reference or an
                // entry shows the Go chip (`PROSE-UI-364`, `PROSE-UI-365`).
                if let Some(at) = self.state.touch_up(now) {
                    // The opening left the keyboard down (`CHROME-688`).
                    self.text_input.focus();
                    let _ = self.feed(&ProseInput::Tap { at, now });
                    let _ = self.feed(&ProseInput::Release);
                    // A long press on a cell opens the page menu where it
                    // held, once the tap put the caret in the cell
                    // (`PROSE-UI-481`). On a misspelled word the menu asks
                    // for its suggestions first (`PROSE-UI-470`).
                    if let Some(command) = self.state.spelling_ask.take() {
                        send_edit(&mut self.outbox, self.document_id, command);
                        self.publish_hover();
                    }
                    if let Some(at) = self.state.menu_at.take() {
                        self.annotations.menu.set(Some(at));
                    }
                }
            }
        }
        Consumed::Yes
    }

    /// Text dropped on the canvas: one insertion at the drop point
    /// (`PROSE-UI-204`).
    pub fn drop_text(&mut self, at: Point<Px<View>>, text: String) -> Consumed {
        self.feed(&ProseInput::Drop { at, text })
    }
}

/// Whether `input` closes Page setup...: a typed character, Escape or a press
/// on the page (`PROSE-UI-325`).
pub(super) fn closes_page_setup(input: &ProseInput) -> bool {
    matches!(
        input,
        ProseInput::Text(_)
            | ProseInput::Press { .. }
            | ProseInput::Key {
                key: ProseKey::Escape,
                ..
            }
    )
}
