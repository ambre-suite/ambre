//! The creation in flight: its draft stays on screen, and the board input
//! waits, until the frame that holds the new element lands (`TOILE-UI-464`,
//! `TOILE-UI-465`).

use super::*;
use ambre_core::{FracMs, TimeSpan};
use std::collections::VecDeque;

/// The longest the view holds a creation's draft and its deferred input
/// while the Logic thread does not answer (`ambre-spec-budgets.md`
/// section 2). Past it the input goes to the board as it stands.
pub(super) const LANDING_WAIT: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(250.0);

/// The most input events one creation in flight defers. The next event
/// ends the wait, so a flood never grows the queue without bound.
const DEFERRED_MAX: ambre_core::Count<DeferredInputs> =
    ambre_core::Count::<DeferredInputs>::new(256);

/// The input events a creation in flight holds back.
enum DeferredInputs {}

impl ambre_core::NarrowCount for DeferredInputs {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DeferredInputs");
}

/// Where an input event goes while a creation waits on its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    /// It reads the board, so it waits for the frame that holds the element.
    Board,
    /// It goes to the text pipe, which reads no board element.
    Pipe,
}

/// One act of the user that waits for the board.
pub(super) enum Held {
    Input(InputEvent),
    /// A copy or a cut, which the browser hands over outside the input path.
    Clipboard(ClipboardWrite),
}

/// Where the answer to a creation stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Sent, and the Logic thread has not named the element yet.
    Sent,
    /// Named by `ElementCreated`. The frame that holds it comes next.
    Created,
}

/// One `CreateElement` the view sent and the board does not show yet.
///
/// The Logic thread mints the element, so the view holds no element to
/// paint or to hit-test before the answer. The release clears the gesture
/// draft at once. Without this hold, the board shows nothing where the user
/// drew, and a press in that window misses the new element.
pub(super) struct Landing {
    token: ambre_bus::Token<ElementCreation>,
    stage: Stage,
    /// What the gesture showed at its release, painted until the frame lands.
    draft: Option<Preview>,
    /// The frame clock of the first frame planned since the send.
    since: Option<Instant<PageLoad>>,
    /// The board input that came since the send, in order.
    deferred: VecDeque<InputEvent>,
}

impl Landing {
    /// The draft painted in place of the element the board does not hold yet.
    pub(super) fn draft(&self) -> Option<&Preview> {
        self.draft.as_ref()
    }

    /// Whether an input deferred here opens an editor once it replays.
    fn opens_editor(&self) -> bool {
        self.deferred.iter().any(|ev| match ev {
            InputEvent::DoubleClick { .. } => true,
            InputEvent::Key { key, mods } => *key == Key::Enter && *mods == ModifierKeys::NONE,
            _ => false,
        })
    }
}

/// The draft of a creation, from the command alone: a shape placed by a
/// click had no drag to preview.
fn draft_of(cmd: &ToileCommand) -> Option<Preview> {
    match cmd {
        ToileCommand::CreateElement {
            kind: ElementKind::Shape(kind),
            at,
            size,
            ..
        } => Some(Preview::Shape {
            kind: *kind,
            rect: Rect::from_origin_size(*at, *size),
        }),
        _ => None,
    }
}

/// Where an input event goes. Typed text and a composition go to the text
/// pipe; every other event reads the board.
fn route(ev: &InputEvent) -> Route {
    match ev {
        InputEvent::Text { .. }
        | InputEvent::CompositionUpdate { .. }
        | InputEvent::CompositionEnd { .. } => Route::Pipe,
        _ => Route::Board,
    }
}

impl ToileView {
    /// Stamp a creation with a fresh token, and return the draft that stands
    /// for it until it lands. `shown` is the preview of the gesture at its
    /// release.
    pub(super) fn stamp_creation(
        &mut self,
        cmd: &mut ToileCommand,
        shown: Option<Preview>,
    ) -> Option<(ambre_bus::Token<ElementCreation>, Option<Preview>)> {
        let (ToileCommand::CreateElement { correlate, .. }
        | ToileCommand::DrawFrame { correlate, .. }) = cmd
        else {
            return None;
        };
        let token = self.next_create_token;
        self.next_create_token = token.next();
        *correlate = Some(token);
        let draft = draft_of(cmd).or(shown);
        Some((token, draft))
    }

    /// Hold a sent creation until its frame lands (`TOILE-UI-464`).
    pub(super) fn await_landing(
        &mut self,
        token: ambre_bus::Token<ElementCreation>,
        draft: Option<Preview>,
    ) {
        // A creation sent while another waits keeps the input already
        // deferred: it replays after both, in the order it came.
        let deferred = self
            .landing
            .take()
            .map(|landing| landing.deferred)
            .unwrap_or_default();
        self.landing = Some(Landing {
            token,
            stage: Stage::Sent,
            draft,
            since: None,
            deferred,
        });
        self.overlay_dirty = true;
    }

    /// Defer `ev` while a creation waits on its frame (`TOILE-UI-465`).
    /// Answers `Yes` when the queue took the event. A full queue ends the
    /// wait, and the event then goes to the board.
    pub(super) fn defer_input(&mut self, ev: &InputEvent) -> Consumed {
        if route(ev) == Route::Pipe {
            return Consumed::No;
        }
        let Some(landing) = self.landing.as_mut() else {
            return Consumed::No;
        };
        if ambre_core::Count::<DeferredInputs>::of(landing.deferred.len()) >= DEFERRED_MAX {
            self.land();
            return Consumed::No;
        }
        landing.deferred.push_back(ev.clone());
        Consumed::Yes
    }

    /// Whether an editor is still to open: that of a note or a text just
    /// placed, or the one a deferred `Enter` or double-click opens. The
    /// first waits for the answer of the Logic thread, past [`LANDING_WAIT`]
    /// too: a letter still has one place to go. A refusal ends it.
    pub(super) fn awaits_editor(&self) -> bool {
        self.edit_open_on_create.is_some()
            || self.edit_pending_open.is_some()
            || self.landing.as_ref().is_some_and(Landing::opens_editor)
    }

    /// Hold `ev` for the editor of the note or the text just placed
    /// (`TOILE-UI-528`). A character key is left to the browser, which hands
    /// its text next: consumed here, the letter would exist nowhere. A chord
    /// and a press are not for the editor.
    pub(super) fn hold_typed(&mut self, ev: &InputEvent) -> Option<Consumed> {
        if !self.awaits_editor()
            || ambre_core::Count::<DeferredInputs>::of(self.edit_typed.len()) >= DEFERRED_MAX
        {
            return None;
        }
        match ev {
            InputEvent::Key { mods, .. } if mods.contains(ModifierKeys::PRIMARY) => return None,
            InputEvent::Key {
                key: Key::Char(_) | Key::Space,
                ..
            } => return Some(Consumed::No),
            InputEvent::Key { .. }
            | InputEvent::Text { .. }
            | InputEvent::CompositionUpdate { .. }
            | InputEvent::CompositionEnd { .. } => {}
            _ => return None,
        }
        // Behind a deferred `Enter`, the text replays with it, in order.
        match self.landing.as_mut().filter(|l| l.opens_editor()) {
            Some(landing) => landing.deferred.push_back(ev.clone()),
            None => self.edit_typed.push(ev.clone()),
        }
        Some(Consumed::Yes)
    }

    /// Whether the editor closes at the next paint. The board takes the input
    /// again from here on.
    fn is_closing(&self) -> bool {
        self.edit_closing && self.editor.is_some()
    }

    /// Hold `ev` until the editor that closes is gone (`TOILE-UI-533`). The
    /// close waits for a paint, which shapes the last letters it commits. A
    /// key right behind `Escape` is for the board, and not for that editor.
    /// A character key keeps its default, and the text the browser hands next
    /// waits behind it: it may open the editor again (`TOILE-UI-060`).
    pub(super) fn behind_close(&mut self, ev: &InputEvent) -> Option<Consumed> {
        if !self.is_closing()
            || matches!(ev, InputEvent::Wheel { .. })
            || (route(ev) == Route::Pipe && self.replay.is_empty())
            || ambre_core::Count::<DeferredInputs>::of(self.replay.len()) >= DEFERRED_MAX
        {
            return None;
        }
        self.hold(Held::Input(ev.clone()));
        Some(Consumed::yes_if(!matches!(
            ev,
            InputEvent::Key { key: Key::Char(_), mods } if !mods.contains(ModifierKeys::PRIMARY)
        )))
    }

    /// Hold `ev` until the answer to a select-all selects the board
    /// (`TOILE-UI-541`). Run at once, a key would act on the selection the
    /// user just replaced. A press or an `Escape` takes the place of the
    /// select-all (`TOILE-UI-396`), unless a held act comes before it.
    ///
    /// A character key is left alone: a board selected whole gives it to the
    /// keymap. Past the bound of the queue the input is dropped, since the
    /// old selection is the one thing it must not reach.
    pub(super) fn behind_select_all(&mut self, ev: &InputEvent) -> Consumed {
        let waits = match ev {
            InputEvent::Key { key, mods } => match key {
                Key::Char(_) => mods.contains(ModifierKeys::PRIMARY),
                Key::Escape => !self.replay.is_empty(),
                _ => true,
            },
            InputEvent::PointerDown { .. }
            | InputEvent::PointerMove { .. }
            | InputEvent::PointerUp { .. }
            | InputEvent::DoubleClick { .. }
            | InputEvent::KeyUp { .. } => !self.replay.is_empty(),
            InputEvent::Wheel { .. }
            | InputEvent::Text { .. }
            | InputEvent::CompositionUpdate { .. }
            | InputEvent::CompositionEnd { .. } => false,
        };
        if !waits || !self.awaits_select_all() {
            return Consumed::No;
        }
        self.hold(Held::Input(ev.clone()));
        Consumed::Yes
    }

    /// Whether the answer to a select-all is on its way. The Logic thread
    /// answers every one for a document it has open, and the board shows its
    /// content from then on.
    pub(super) fn awaits_select_all(&self) -> bool {
        self.select_all_pending && self.shows_content()
    }

    /// Queue `act` for the replay, within the bound of the queue.
    pub(super) fn hold(&mut self, act: Held) {
        if ambre_core::Count::<DeferredInputs>::of(self.replay.len()) < DEFERRED_MAX {
            self.replay.push_back(act);
        }
    }

    /// Read one Logic-thread event against the creation in flight.
    pub(super) fn landing_heard(&mut self, ev: &ToileEvent) {
        // A refused note or text opens no editor, early or late.
        if matches!(ev, ToileEvent::Error(_)) {
            self.edit_open_on_create = None;
            self.select_on_create = None;
        }
        let Some(landing) = self.landing.as_mut() else {
            return;
        };
        match (landing.stage, ev) {
            (Stage::Sent, ToileEvent::ElementCreated { correlate, .. })
                if *correlate == Some(landing.token) =>
            {
                landing.stage = Stage::Created;
            }
            // The Logic thread answers a creation it refuses with an error,
            // and with no frame.
            (Stage::Sent, ToileEvent::Error(_)) => self.land(),
            (Stage::Created, ToileEvent::ViewportData(_)) => self.land(),
            _ => {}
        }
    }

    /// Give up on a creation the Logic thread has not answered within
    /// [`LANDING_WAIT`]: the board takes its input as it stands.
    pub(super) fn landing_deadline(&mut self, now: Instant<PageLoad>) {
        let Some(landing) = self.landing.as_mut() else {
            return;
        };
        let since = *landing.since.get_or_insert(now);
        if now - since > LANDING_WAIT {
            tracing::warn!("Toile: no answer to a creation in time, the input goes on");
            self.land();
        }
    }

    /// End the wait: drop the draft, and queue the deferred input for the
    /// replay that follows the drain.
    fn land(&mut self) {
        if let Some(landing) = self.landing.take() {
            self.replay
                .extend(landing.deferred.into_iter().map(Held::Input));
            self.overlay_dirty = true;
        }
    }

    /// Hand the input deferred behind a creation to the board, in order. An
    /// event that meets a new creation waits again behind it, and an event
    /// that closes an editor keeps the rest for after the paint. A select-all
    /// keeps the rest for after its answer.
    pub(super) fn replay_input(&mut self) {
        while !self.is_closing()
            && !self.awaits_select_all()
            && let Some(act) = self.replay.pop_front()
        {
            match act {
                Held::Input(ev) => {
                    let _ = self.handle_input(&ev);
                }
                // The browser took its answer when the user copied.
                Held::Clipboard(write) => {
                    let _ = self.clipboard_write(write);
                }
            }
        }
    }

    /// Drop the creation and the select-all in flight, and the input behind
    /// them: the board is gone.
    pub(super) fn forget_landing(&mut self) {
        self.landing = None;
        self.select_all_pending = false;
        self.replay.clear();
    }
}
