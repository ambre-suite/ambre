//! The input the view takes: the keys and pointer events of the list and the
//! composer, the clipboard and a paste.

use super::{Drag, MurmureView, PageStep, Press, Repaint, down, on_screen};
use crate::message::{LogicCommand, MurmureCommand};
use crate::ui::commands::EMOJI_KEY;
use crate::ui::composer::{Composition, DraftOf, also_said};
use crate::ui::list::ListRow;
use crate::ui::select::Selecting;
use ambre_canvas::{InputEvent, PointerButton};
use ambre_commands::{ClipboardWrite, FunctionKey, Key, KeyBinding, ModifierKeys};
use ambre_core::index::Delta;
use ambre_core::{Css, Px, Vector};
use ambre_draw::Consumed;

impl MurmureView {
    /// The region follows the pointer, and the wheel scrolls it. A trackpad
    /// glide that pauses coasts on; a notch never does (`KINETIC-002`). The
    /// pinch chord is the page's zoom, so the list leaves it. Page Up, Page
    /// Down and End jump through the list. Up and Down move the focus, and a
    /// key with a modifier is the browser's (`MURMURE-504`, `MURMURE-505`,
    /// `MURMURE-205`). The ContextMenu key and Shift+F10 open the actions of
    /// the focused message (`MURMURE-511`).
    ///
    /// Shift+Page Up goes to the unread line (`MURMURE-175`), and Escape
    /// marks the channel read (`MURMURE-522`).
    ///
    /// A click on a band, or Enter on a focused one, asks for its segment
    /// again (`MURMURE-513`).
    ///
    /// A drag of the main button selects text, and leaves the press to the
    /// page, so the canvas takes the focus (`MURMURE-425`).
    ///
    /// The composer takes the text of the pipe, and a press in its band. Once
    /// it holds the focus, it takes the keys it edits with. Page Up and Page
    /// Down still move the list.
    pub fn handle_input(&mut self, ev: &InputEvent) -> Consumed {
        // A command waits in the outbox, so the page refuses input until it
        // drains (`BUS-022`). Consuming the event is what makes the refusal
        // visible, as on the page, the board and the grid.
        if self.busy() {
            return Consumed::Yes;
        }
        if !matches!(
            ev,
            InputEvent::PointerMove { .. } | InputEvent::PointerUp { .. }
        ) {
            self.leave_linked();
        }
        // A new tile under the pointer shows its pin button instead (`MURMURE-668`).
        if let InputEvent::PointerMove { at } = *ev {
            let at = Some(on_screen(at));
            if let Some(placed) = self.placed()
                && placed.hovered(at) != placed.hovered(self.call_hover)
            {
                self.dirty = Repaint::Due;
            }
            self.call_hover = at;
        }
        // The video region lies at the top of the region, in its own coordinates.
        if let InputEvent::PointerDown {
            at,
            button: PointerButton::Primary,
            ..
        } = *ev
            && let Some(press) = self.call_press(on_screen(at))
        {
            // The page turns or pins, and writes nothing into the channel (`MURMURE-670`).
            (self.reads.press_call)(press);
            return Consumed::Yes;
        }
        let ev = &self.lift(ev);
        if let Some(consumed) = self.composer_input(ev) {
            self.typed();
            self.dirty = Repaint::Due;
            return consumed;
        }
        match *ev {
            InputEvent::PointerDown {
                at: pointer,
                button,
                ..
            } => {
                let at = on_screen(pointer);
                self.hover = Some(at);
                // A press in the list gives the keys back to it.
                if self.composer.focused() {
                    self.composer.blur();
                    self.dirty = Repaint::Due;
                }
                if button == PointerButton::Secondary {
                    // The page's menu event follows, and opens the actions of
                    // the message found here (`MURMURE-422`).
                    (self.reads.act_on)(self.target_at(pointer, Press::Click));
                } else if button == PointerButton::Primary && !self.on_jump(at) {
                    self.selecting = Selecting {
                        press: Some(pointer),
                        ..Selecting::default()
                    };
                    self.drag = Some(Drag::Held);
                    self.dirty = Repaint::Due;
                }
            }
            InputEvent::PointerMove { at } => {
                self.hover = Some(on_screen(at));
                self.point_at(Some(at));
                self.bar_points(at);
                if let Some(drag) = self.drag.as_mut() {
                    *drag = Drag::Moved;
                    self.selecting.drag = Some(at);
                    self.dirty = Repaint::Due;
                    self.drag_past_edge(at.y);
                }
            }
            InputEvent::PointerUp { at: pointer, .. } => {
                let at = on_screen(pointer);
                self.hover = Some(at);
                let drag = self.drag.take();
                if drag == Some(Drag::Moved) {
                    self.selecting.drag = Some(pointer);
                    self.dirty = Repaint::Due;
                    return Consumed::No;
                }
                if self.on_jump(at) {
                    self.rest_at_latest();
                    return Consumed::Yes;
                }
                // A click of the main button on a band asks for its segment
                // again (`MURMURE-513`).
                if drag == Some(Drag::Held) && self.retry_at(pointer.y) {
                    return Consumed::Yes;
                }
                // A click that moved nothing may land on a link, which the
                // next paint finds under it (`MURMURE-567`).
                if drag == Some(Drag::Held) {
                    self.selecting.click = Some(pointer);
                    self.dirty = Repaint::Due;
                }
            }
            InputEvent::Key {
                key,
                mods: mods @ (ModifierKeys::NONE | ModifierKeys::SHIFT),
            } => {
                let shift = mods.contains(ModifierKeys::SHIFT);
                match key {
                    Key::ContextMenu => (self.reads.act_on)(self.target_of_focus()),
                    Key::F(FunctionKey::F10) if shift => {
                        (self.reads.act_on)(self.target_of_focus())
                    }
                    Key::PageUp if shift => self.rest_at_first_unread(),
                    Key::PageDown => self.page(PageStep::Down),
                    Key::PageUp => self.page(PageStep::Up),
                    Key::End => self.rest_at_latest(),
                    Key::ArrowDown => self.move_focus(Delta::<ListRow>::new(1)),
                    Key::ArrowUp => self.move_focus(Delta::<ListRow>::new(-1)),
                    Key::Enter if self.retry_focus() => {}
                    Key::Escape if self.mark_shown_read() || self.close_thread() => {}
                    _ => return Consumed::No,
                }
                return Consumed::Yes;
            }
            InputEvent::Wheel {
                delta,
                mods: ModifierKeys::NONE,
            } => {
                let line = ambre_canvas::WHEEL_LINE;
                let page = self.list_height().on_page(Px::<Css>::ZERO);
                let px = delta.to_px(Vector::new(line, line), Vector::new(page, page));
                let now = (self.reads.now)();
                let step = self.kinetic.wheel(down(px.dy), delta.mode(), now);
                self.scroll_by(step);
                return Consumed::Yes;
            }
            _ => {}
        }
        Consumed::No
    }

    /// The share of `ev` the composer takes, and whether its default is
    /// prevented. `None` leaves it to the list.
    fn composer_input(&mut self, ev: &InputEvent) -> Option<Consumed> {
        let channel = self.writes_in()?;
        match *ev {
            InputEvent::Text { ref text } => self.composer.text(channel, text),
            InputEvent::CompositionUpdate { ref text } => {
                self.composer.compose(channel, text, Composition::Preview);
            }
            InputEvent::CompositionEnd { ref text } => {
                self.composer.compose(channel, text, Composition::Final)
            }
            // A press on the box under a thread's field checks it, and
            // leaves the keys where they were (`MURMURE-531`).
            InputEvent::PointerDown { at, button, .. }
                if button == PointerButton::Primary && self.composer.on_also(at) =>
            {
                self.composer.toggle_also(channel);
            }
            InputEvent::DoubleClick { at } if self.composer.on_also(at) => {}
            // A press on a file of the draft takes it off (`MURMURE-132`).
            InputEvent::PointerDown { at, button, .. }
                if button == PointerButton::Primary && self.composer.file_at(at).is_some() =>
            {
                if let Some(index) = self.composer.file_at(at) {
                    self.composer.uploads_mut().remove(channel, index);
                }
            }
            InputEvent::PointerDown { at, button, .. } if self.in_composer(at.y) => {
                self.hover = Some(on_screen(at));
                if button != PointerButton::Primary {
                    // No message is under the band.
                    (self.reads.act_on)(None);
                    return Some(Consumed::No);
                }
                self.composer.press(channel, at);
                // The pipe takes the keys. The press is consumed, so the
                // canvas does not take the focus back.
                self.reads.pipe.focus();
            }
            InputEvent::PointerMove { at } if self.composer.drag_to(channel, at).is_yes() => {
                self.hover = Some(on_screen(at));
            }
            InputEvent::PointerUp { .. } if self.composer.release().is_yes() => {}
            InputEvent::DoubleClick { at } if self.in_composer(at.y) => {
                self.composer.word_at(channel, at);
            }
            InputEvent::Key { key, mods } if self.composer.focused() => {
                // The host folds the control and the command keys into one
                // accelerator, so the composer's chords hold on every
                // platform (`UI-THREAD-028`).
                let pressed = Some(key);
                // Up in an empty composer edits the member's latest message,
                // or reply in a thread (`MURMURE-178`, `MURMURE-527`). With
                // none, it moves the caret as ever.
                if pressed == Some(Key::ArrowUp)
                    && mods == ModifierKeys::NONE
                    && self.composer.blank(channel)
                    && let Some(edit) = self.last_own_edit(channel)
                {
                    self.composer.start_edit(edit);
                    return Some(Consumed::Yes);
                }
                if pressed.map(|key| KeyBinding::new(mods, key)) == Some(EMOJI_KEY) {
                    (self.reads.ask_emoji)(self.region);
                    return Some(Consumed::Yes);
                }
                if !pressed.is_some_and(|key| self.composer.key(channel, key, mods).is_yes()) {
                    return None;
                }
                // The box is drawn, so its turn by Alt+Enter is said
                // (`MURMURE-535`).
                if pressed == Some(Key::Enter)
                    && mods.contains(ModifierKeys::ALT)
                    && !mods.contains(ModifierKeys::SHIFT)
                    && matches!(channel, DraftOf::Thread(..))
                {
                    let checked = self.composer.also_in_channel(channel);
                    (self.reads.announce)(&also_said(checked));
                }
            }
            _ => return None,
        }
        Some(Consumed::Yes)
    }

    /// The text a copy or a cut puts on the clipboard. The composer's
    /// selection, while it holds the focus, else the list's (`MURMURE-426`).
    /// A cut takes the text out of the draft. The list's text stays.
    pub fn clipboard(&mut self, write: ClipboardWrite) -> Option<String> {
        if let Some(channel) = self.writes_in()
            && self.composer.focused()
        {
            if write == ClipboardWrite::Copy {
                return self.composer.selected(channel);
            }
            let text = self.composer.cut(channel);
            self.typed();
            self.dirty = Repaint::Due;
            return text;
        }
        self.copy().filter(|_| write == ClipboardWrite::Copy)
    }

    /// A paste lands in the composer of the region, as text.
    pub fn paste(&mut self, text: &str) {
        if let Some(channel) = self.writes_in()
            && !text.is_empty()
        {
            self.composer.text(channel, text);
            self.typed();
            self.dirty = Repaint::Due;
        }
    }

    /// A key changed the draft: the engine refreshes the user's typing
    /// indicator, once per typing period (`MURMURE-515`). A thread's draft
    /// names its root (`MURMURE-536`).
    pub(super) fn typed(&mut self) {
        if !self.composer.take_typed() {
            return;
        }
        let (channel_id, thread) = match self.writes_in() {
            Some(DraftOf::Channel(channel)) => (channel, None),
            Some(DraftOf::Thread(channel, root)) => (channel, Some(root)),
            None => return,
        };
        let now = self.now();
        self.send_lossy(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::Typing { now, thread },
        });
    }
}
