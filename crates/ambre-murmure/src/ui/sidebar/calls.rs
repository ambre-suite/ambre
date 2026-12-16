//! The calls live in the channels of the sidebar, and who sits in each.

use ambre_core::id::{Channel, Id, User};
use std::collections::HashMap;

/// The live call of a channel the sidebar marks, as the relay last answered who is in it
/// (`MURMURE-689`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveCall {
    /// The members seated in the call, each once.
    pub members: Vec<Id<User>>,
}

/// A count of the participants of a live call, which the sidebar shows: `Count<Seated>`.
pub enum Seated {}

impl ambre_core::NarrowCount for Seated {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SeatedParticipants");
}

/// The faces the entry of the channel shown draws of its call, before `+N` counts the others
/// (`MURMURE-690`).
const SHOWN_FACES: ambre_core::Count<Seated> = ambre_core::Count::<Seated>::new(4);

impl LiveCall {
    /// The count the sidebar shows beside the call mark (`MURMURE-689`).
    #[must_use]
    pub fn count(&self) -> ambre_core::Count<Seated> {
        ambre_core::Count::<Seated>::of(self.members.len())
    }

    /// The faces the entry of the channel shown draws: four at most, in their order of arrival.
    /// The count beside them is the others, which `+N` names (`MURMURE-690`).
    #[must_use]
    pub fn faces(&self) -> (&[Id<User>], ambre_core::Count<Seated>) {
        let shown = self
            .members
            .get(..usize::try_from(SHOWN_FACES.get()).unwrap_or(usize::MAX))
            .unwrap_or(&self.members);
        (shown, self.count().minus(SHOWN_FACES))
    }
}

/// The live calls the page knows, by channel: the answers of the relay to the asks of who is in
/// each call (`MURMURE-595`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveCalls(HashMap<Id<Channel>, LiveCall>);

impl LiveCalls {
    /// Takes the answer `members` for the call of `channel`. A call with nobody seated, or one
    /// the relay holds no state of, leaves the sidebar.
    pub fn answer(&mut self, channel: Id<Channel>, members: &ambre_bus::CallMembers) {
        match members {
            ambre_bus::CallMembers::Live(seated) if !seated.is_empty() => {
                self.0.insert(
                    channel,
                    LiveCall {
                        members: seated.clone(),
                    },
                );
            }
            ambre_bus::CallMembers::Live(_) | ambre_bus::CallMembers::Gone => {
                self.0.remove(&channel);
            }
        }
    }

    /// The live call of `channel`, if the page knows one.
    #[must_use]
    pub fn of(&self, channel: Id<Channel>) -> Option<&LiveCall> {
        self.0.get(&channel)
    }

    /// Forgets the call of `channel`: the channel left the sidebar.
    pub fn forget(&mut self, channel: Id<Channel>) {
        self.0.remove(&channel);
    }
}

#[cfg(test)]
#[path = "calls_tests.rs"]
mod tests;
