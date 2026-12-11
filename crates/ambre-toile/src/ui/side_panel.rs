//! The open state of a side panel, the comments panel or the deck panel.

/// Whether a side panel (comments, deck) is open. A closed panel re-reads
/// nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelState {
    #[default]
    Closed,
    Open,
}

impl PanelState {
    /// The panel shows.
    pub fn is_open(self) -> bool {
        self == Self::Open
    }
}
