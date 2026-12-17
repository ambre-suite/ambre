//! The direct messages that wait for this user's answer, which the sidebar
//! lists above the channels (the Murmure channels spec).
//!
//! The relay lists them, and the view keeps them as rows until it hears an
//! answer settled. The relay serves no key of a channel before an accept, so
//! a row names people alone.

use ambre_bus::{AnswerOutcome, DirectAnswer, DirectRequest, RestCommand};
use ambre_core::id::{Channel, Id};
use ambre_core::{DisplayName, Validated};

/// One request the sidebar shows, and the answer on its way, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestRow {
    /// The request as the relay listed it.
    pub request: DirectRequest,
    /// The answer sent and not yet settled. The row offers no second one.
    pub answering: Option<DirectAnswer>,
}

/// The requests the sidebar shows, oldest first, as the relay last listed
/// them (`MURMURE-901`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirectRequests {
    rows: Vec<RequestRow>,
}

impl DirectRequests {
    /// The rows, in the relay's order.
    #[must_use]
    pub fn rows(&self) -> &[RequestRow] {
        &self.rows
    }

    /// Take a new listing. A request still listed keeps the answer on its
    /// way, so a listing that overtook the answer sends it no second time.
    pub fn listed(&mut self, requests: &[DirectRequest]) {
        let rows = requests
            .iter()
            .map(|request| RequestRow {
                request: request.clone(),
                answering: self
                    .rows
                    .iter()
                    .find(|row| row.request.channel_id == request.channel_id)
                    .and_then(|row| row.answering),
            })
            .collect();
        self.rows = rows;
    }

    /// The command that sends `answer` to the request of `channel`. `None`
    /// for a request the sidebar does not show, or one already answered.
    pub fn answer(&mut self, channel: Id<Channel>, answer: DirectAnswer) -> Option<RestCommand> {
        let row = self
            .rows
            .iter_mut()
            .find(|row| row.request.channel_id == channel && row.answering.is_none())?;
        row.answering = Some(answer);
        Some(RestCommand::AnswerDirectRequest {
            channel_id: channel,
            answer,
        })
    }

    /// Settle the answer to the request of `channel`. A request the relay
    /// took or no longer holds leaves the sidebar (`MURMURE-902`,
    /// `MURMURE-903`, `MURMURE-904`). One whose answer failed stays, and
    /// offers its answers again.
    pub fn answered(&mut self, channel: Id<Channel>, outcome: AnswerOutcome) {
        match outcome {
            AnswerOutcome::Done | AnswerOutcome::Gone => {
                self.rows.retain(|row| row.request.channel_id != channel);
            }
            AnswerOutcome::Failed => self
                .rows
                .iter_mut()
                .filter(|row| row.request.channel_id == channel)
                .for_each(|row| row.answering = None),
        }
    }

    /// Forget every request: the next person on the device reads none.
    pub fn clear(&mut self) {
        self.rows.clear();
    }
}

impl super::Sidebar {
    /// The requests the sidebar lists above the channels (`MURMURE-901`).
    #[must_use]
    pub fn requests(&self) -> &DirectRequests {
        &self.requests
    }

    /// The requests, to take a listing or settle an answer.
    pub fn requests_mut(&mut self) -> &mut DirectRequests {
        &mut self.requests
    }

    /// Take the members `channel` waits for, none once every member
    /// answered (`MURMURE-907`).
    pub fn set_awaiting(&mut self, channel: Id<Channel>, names: Vec<Validated<DisplayName>>) {
        if names.is_empty() {
            self.awaiting.remove(&channel);
        } else {
            self.awaiting.insert(channel, names);
        }
    }

    /// The members `channel` waits for, by name.
    #[must_use]
    pub fn awaiting_of(&self, channel: Id<Channel>) -> &[Validated<DisplayName>] {
        self.awaiting.get(&channel).map_or(&[], Vec::as_slice)
    }
}

/// The words of a request row: who asks (`MURMURE-901`).
#[must_use]
pub fn request_title(from: &Validated<DisplayName>) -> String {
    ambre_commands::trf!(
        "{} wants to message you",
        "{} souhaite vous \u{e9}crire",
        from.as_str()
    )
}

/// The words a direct message shows for the members who have not answered
/// its request yet, `None` when every member answered (`MURMURE-907`).
#[must_use]
pub fn awaiting_title(names: &[Validated<DisplayName>]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let names = names
        .iter()
        .map(Validated::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    Some(ambre_commands::trf!(
        "Waiting for {}",
        "En attente de {}",
        names
    ))
}

/// The unit tests of the request rows.
#[cfg(test)]
#[path = "requests_tests.rs"]
mod tests;
