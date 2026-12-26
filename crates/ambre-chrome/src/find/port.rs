//! The way to the find panel, which a handler, a view and the panel share.

use ambre_core::index::{Len, Pos};
use ambre_core::search::Match;
use leptos::prelude::*;

use super::state::{FindAsk, FindMode, FindMsg, FindPosition, FindRules, FindState};

/// The way to the panel of a page: what it holds, and what takes its asks.
/// It is `Copy`, so a handler and a view each keep one.
#[derive(Clone, Copy)]
pub struct FindPort {
    pub(super) state: RwSignal<FindState>,
    asks: StoredValue<Vec<FindAsk>>,
    /// Told at each ask, and at each opening.
    asked: Trigger,
    pub(super) opened: Trigger,
}

impl FindPort {
    /// A closed panel under `rules`.
    #[must_use]
    pub fn new(rules: &'static FindRules) -> Self {
        Self {
            state: RwSignal::new(FindState::new(rules)),
            asks: StoredValue::new(Vec::new()),
            asked: Trigger::new(),
            opened: Trigger::new(),
        }
    }

    /// Open the panel in `mode`. A `text` fills the query field and is
    /// searched at once.
    pub fn open(self, mode: FindMode, text: Option<String>) {
        self.send(FindMsg::Open(mode, text));
        self.opened.notify();
    }

    /// Take `msg` in, and keep what it asks for [`Self::take`].
    pub fn send(self, msg: FindMsg) {
        let ask = self.state.try_update(|state| state.update(msg)).flatten();
        if let Some(ask) = ask {
            self.asks.update_value(|asks| asks.push(ask));
            self.asked.notify();
        }
    }

    /// The rows the panel shows, `None` while it is closed.
    #[must_use]
    pub fn rows(self) -> Option<FindMode> {
        self.state.with(FindState::rows)
    }

    /// Show where a search left its walk.
    pub fn found(self, active: Option<Pos<Match>>, total: Len<Match>) {
        self.send(FindMsg::Found(FindPosition::new(active, total)));
    }

    /// What the panel asked since the last call, oldest first. It tracks the
    /// next ask.
    #[must_use]
    pub fn take(self) -> Vec<FindAsk> {
        self.asked.track();
        self.asks
            .try_update_value(std::mem::take)
            .unwrap_or_default()
    }
}
