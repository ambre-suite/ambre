//! What an update posts, read from its own summary: a new message and who
//! it names, or any other update (`PUSH-019`, `PUSH-020`).

use super::*;

impl UpdateFrame {
    /// What the update posts, read from its own summary. An update whose
    /// summary says new content adds a message, and the relay may wake the
    /// devices of its channel. Any other update, a summary that does not
    /// read included, adds none (`PUSH-019`, `PUSH-020`).
    #[must_use]
    pub fn posting(&self) -> Posting {
        let summary = FixedBytes::<SessionNonce>::split_from(&self.0)
            .and_then(|(_, rest)| rest.split_first())
            .filter(|(marker, _)| {
                matches!(
                    SummaryMarker::from_byte(**marker),
                    Ok(SummaryMarker::Present)
                )
            })
            .and_then(|(_, rest)| ActivitySummary::decode(rest).ok());
        match summary {
            Some((summary, _)) if summary.kind == ambre_core::activity::ActivityKind::Content => {
                let channel = match summary.mentions_all {
                    ambre_core::activity::MentionScope::All => ChannelMention::Named,
                    ambre_core::activity::MentionScope::Named => ChannelMention::Unnamed,
                };
                Posting::Message(PushRoute::of(summary.mentions, channel))
            }
            _ => Posting::Other,
        }
    }
}

/// What an update posts, as the relay reads it beside the sealed update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Posting {
    /// A new message, and who it names (`PUSH-002`).
    Message(Option<PushRoute>),
    /// An edit, a reaction or any other update.
    Other,
}
