//! What the page holds of the open sessions of the account, which the
//! settings list as signed-in devices (`ambre-spec-session.md` section 3).
//!
//! The Sync worker reads the list and opens the names. The page asks for it
//! when the settings open, and again after each end. A row thus leaves the
//! list on the answer of the relay, never before (`CHROME-679`).

use ambre_bus::{OpenSession, Request, RestCommand, RestEvent, SessionAsk};
use ambre_core::Seq;
use ambre_logic::app::{LogicCommand, UiEvent};
use leptos::prelude::*;

use crate::outbox::ShellOutbox;

/// What the settings show of the list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Listed {
    /// Asked, with no answer yet.
    Reading,
    /// The relay did not answer, or refused.
    Unread,
    /// The sessions, this device's first.
    Read(Vec<OpenSession>),
}

/// The question an end asks.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Asked {
    pub(crate) ask: SessionAsk,
    /// The session named. `None` for all the others.
    pub(crate) session: Option<OpenSession>,
}

/// The list of the settings, its question, and the requests that wait.
#[derive(Clone, Debug)]
pub(crate) struct List {
    pub(crate) listed: Listed,
    pub(crate) asked: Option<Asked>,
    /// The end that waits for the relay. Its controls are idle until then.
    ending: Option<(Seq<Request>, SessionAsk)>,
    /// The read that waits, so a late answer to an older one changes nothing.
    reading: Option<Seq<Request>>,
}

/// The [`List`] the views read. One signal holds it all: each more signal
/// type weighs 2 KB in the Main module.
#[derive(Clone, Copy)]
pub(crate) struct Devices(RwSignal<List>);

/// Whose event the page heard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Heard {
    /// The answer to a read of the list: no one else awaits it.
    List,
    /// The relay ended what this ask named.
    Ended(SessionAsk),
    /// Not of the list, or a refused end whose failure a toast names.
    Other,
}

impl List {
    /// Whether an end waits for the relay.
    pub(crate) const fn is_ending(&self) -> bool {
        self.ending.is_some()
    }

    /// Asks for the list. The one shown stays until the answer.
    fn read(&mut self, outbox: &ShellOutbox) {
        let id = ambre_bus::next_request();
        self.reading = Some(id);
        let ask = SessionAsk::List;
        let cmd = RestCommand::Sessions { ask };
        if !outbox.send(LogicCommand::Rest { id, cmd }).accepted() {
            self.listed = Listed::Unread;
        } else if self.listed == Listed::Unread {
            self.listed = Listed::Reading;
        }
    }

    /// Asks the relay to end what the question names.
    fn end(&mut self, outbox: &ShellOutbox) {
        let Some(Asked { ask, .. }) = self.asked.take() else {
            return;
        };
        let id = ambre_bus::next_request();
        let cmd = RestCommand::Sessions { ask };
        if outbox.send(LogicCommand::Rest { id, cmd }).accepted() {
            self.ending = Some((id, ask));
        }
    }

    fn hear(&mut self, ev: &UiEvent, outbox: &ShellOutbox) -> Heard {
        match ev {
            UiEvent::Rest {
                id,
                evt: RestEvent::Sessions { sessions },
            } => {
                if *id == self.reading {
                    self.listed = Listed::Read(sessions.clone());
                }
                Heard::List
            }
            UiEvent::ApiError { id: Some(id), .. } if Some(*id) == self.reading => {
                self.listed = Listed::Unread;
                Heard::List
            }
            UiEvent::Rest { id: Some(id), .. } | UiEvent::ApiError { id: Some(id), .. } => {
                let Some((_, ask)) = self.ending.take_if(|(ending, _)| ending == id) else {
                    return Heard::Other;
                };
                self.read(outbox);
                if matches!(ev, UiEvent::Rest { .. }) {
                    Heard::Ended(ask)
                } else {
                    Heard::Other
                }
            }
            _ => Heard::Other,
        }
    }
}

impl Devices {
    pub(crate) fn new() -> Self {
        Self(RwSignal::new(List {
            listed: Listed::Reading,
            asked: None,
            ending: None,
            reading: None,
        }))
    }

    /// Reads the state for a view, which draws again at each change.
    pub(crate) fn with<T>(self, view: impl FnOnce(&List) -> T) -> T {
        self.0.with(view)
    }

    /// Asks for the list.
    pub(crate) fn read(self, outbox: &ShellOutbox) {
        self.0.update(|list| list.read(outbox));
    }

    /// Shows the question of `asked`, or closes the one shown.
    pub(crate) fn question(self, asked: Option<Asked>) {
        self.0.update(|list| list.asked = asked);
    }

    /// Asks the relay to end what the question names.
    pub(crate) fn end(self, outbox: &ShellOutbox) {
        self.0.update(|list| list.end(outbox));
    }

    /// Takes the answers to the requests of the list. Each end reads the
    /// list again, a refused one too: the session may have ended already.
    /// An event of no request of the list draws nothing again.
    pub(crate) fn hear(self, ev: &UiEvent, outbox: &ShellOutbox) -> Heard {
        self.0
            .try_maybe_update(|list| {
                let heard = list.hear(ev, outbox);
                let ours = heard != Heard::Other || matches!(ev, UiEvent::ApiError { .. });
                (ours, heard)
            })
            .unwrap_or(Heard::Other)
    }
}
