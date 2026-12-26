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

/// The list of the settings, and the requests that wait.
#[derive(Clone, Copy)]
pub(crate) struct Devices {
    pub(crate) listed: RwSignal<Listed>,
    /// The end that waits for the relay. Its controls are idle until then.
    pub(crate) ending: RwSignal<Option<(Seq<Request>, SessionAsk)>>,
    /// The read that waits, so a late answer to an older one changes nothing.
    reading: StoredValue<Option<Seq<Request>>>,
}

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

impl Devices {
    pub(crate) fn new() -> Self {
        Self {
            listed: RwSignal::new(Listed::Reading),
            ending: RwSignal::new(None),
            reading: StoredValue::new(None),
        }
    }

    /// Asks for the list. The one shown stays until the answer.
    pub(crate) fn read(self, outbox: &ShellOutbox) {
        let id = ambre_bus::next_request();
        self.reading.set_value(Some(id));
        if self.listed.get_untracked() == Listed::Unread {
            self.listed.set(Listed::Reading);
        }
        let ask = SessionAsk::List;
        let cmd = RestCommand::Sessions { ask };
        if !outbox.send(LogicCommand::Rest { id, cmd }).accepted() {
            self.listed.set(Listed::Unread);
        }
    }

    /// Asks the relay to end what `ask` names.
    pub(crate) fn end(self, outbox: &ShellOutbox, ask: SessionAsk) {
        let id = ambre_bus::next_request();
        let cmd = RestCommand::Sessions { ask };
        if outbox.send(LogicCommand::Rest { id, cmd }).accepted() {
            self.ending.set(Some((id, ask)));
        }
    }

    /// Takes the answers to the requests of the list. Each end reads the
    /// list again, a refused one too: the session may have ended already.
    pub(crate) fn hear(self, ev: &UiEvent, outbox: &ShellOutbox) -> Heard {
        let reading = self.reading.get_value();
        match ev {
            UiEvent::Rest {
                id,
                evt: RestEvent::Sessions { sessions },
            } => {
                if *id == reading {
                    self.listed.set(Listed::Read(sessions.clone()));
                }
                Heard::List
            }
            UiEvent::ApiError { id: Some(id), .. } if Some(*id) == reading => {
                self.listed.set(Listed::Unread);
                Heard::List
            }
            UiEvent::Rest { id: Some(id), .. } | UiEvent::ApiError { id: Some(id), .. } => {
                let Some((_, ask)) = self
                    .ending
                    .get_untracked()
                    .filter(|(ending, _)| ending == id)
                else {
                    return Heard::Other;
                };
                self.ending.set(None);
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
