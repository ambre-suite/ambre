//! What a person decides on the suggestions of a document
//! (`features/ambre-spec-prose-track-changes.md`).

use ambre_core::id::{Id, Suggestion};

/// One decision on what suggestion mode recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuggestionVerdict {
    /// Apply every span of one suggestion (`PROSE-FEAT-083`).
    Accept { suggestion_id: Id<Suggestion> },
    /// Cancel every span of one suggestion (`PROSE-FEAT-273`).
    Reject { suggestion_id: Id<Suggestion> },
    /// Apply every pending suggestion.
    AcceptAll,
    /// Cancel every pending suggestion.
    RejectAll,
}

impl SuggestionVerdict {
    /// What the person was doing, as a refusal names it.
    pub(super) const fn doing(self) -> &'static str {
        match self {
            Self::Accept { .. } => "accepting the suggestion",
            Self::Reject { .. } => "rejecting the suggestion",
            Self::AcceptAll => "accepting every suggestion",
            Self::RejectAll => "rejecting every suggestion",
        }
    }
}
