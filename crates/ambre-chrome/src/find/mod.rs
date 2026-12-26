//! The find panel of Prose, Trame and Toile (`ambre-spec-find.md` section 4):
//! one panel, whose rows and refinements each application picks.

/// The panel on the page.
mod panel;
/// The way to the panel, which a handler and a view share.
mod port;
/// What the panel holds, and what each of its messages changes.
mod state;

pub use panel::FindPanel;
pub use port::FindPort;
pub use state::{
    FindAsk, FindMode, FindMsg, FindPosition, FindRules, FindState, FindTerms, FindToggle,
    FindWalk, ReplaceReach, SearchOn,
};
