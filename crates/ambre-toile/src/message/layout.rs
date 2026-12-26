//! The auto-layout spec of a frame (`toile-auto-layout`).

use ambre_core::{Board, Px};
use serde::{Deserialize, Serialize};

// -----------------------------------------------------------------------------
// Auto-layout spec (`toile-auto-layout`) -- the CRDT design intent carried
// by a frame. The pure `solve_layout` solver that turns this spec + child sizes
// into positions lives in the engine (`ambre_toile::logic::autolayout`); only the
// shared value types live here so `SetAutoLayout` can carry them across
// `AppCommand::Toile`.
// -----------------------------------------------------------------------------

/// Main-axis flow of an [`AutoLayout`] (`toile-auto-layout`). `Wrap` is a
/// horizontal flow that breaks into rows when a child would overflow the content
/// box width.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Horizontal,
    Vertical,
    Wrap,
}

/// What an [`ToileCommand::AlignElements`] does to the selection it names
/// (`toile-elements section 1.7`).
///
/// The six alignments put every box on one edge or centre line of the
/// selection's union box. The two distributions pin the extreme boxes and
/// equalize the gaps between the rest. Distinct from [`Align`], which is a
/// persisted auto-layout rule on a frame. This one is a one-shot batch of
/// coordinates, and the document keeps no trace of it.
///
/// [`ToileCommand::AlignElements`]: super::ToileCommand::AlignElements
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlignOp {
    Left,
    HCenter,
    Right,
    Top,
    VCenter,
    Bottom,
    DistributeH,
    DistributeV,
}

/// Distribution of children along the main axis within the free space
/// (`toile-auto-layout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Start,
    Center,
    End,
    SpaceBetween,
}

/// Where a child sits across the direction of the layout
/// (`toile-auto-layout`). A wrapping layout places it in its own row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrossAlign {
    Start,
    Center,
    End,
}

/// How the solver sizes a child on the main axis (`toile-auto-layout`). `Hug`
/// and `Fill` are the Figma resize modes. From the pure solver's view `Hug` ==
/// `Fixed`, since the frame rect is an input and "hug content" changes nothing
/// about the children.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sizing {
    Hug,
    Fill,
    Fixed,
}

/// Auto-layout spec carried by a frame (`toile-auto-layout`). The document
/// holds each field under a key of its own, and a frame with no direction has
/// free positioning. The spec carries shared design intent. The solver derives
/// the positions and never persists them (`toile-auto-layout`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoLayout {
    /// Main-axis flow.
    pub direction: Direction,
    /// Space between consecutive children on the main axis.
    pub gap: Px<Board>,
    /// The inset of the content box inside the frame.
    pub padding: Padding,
    /// Main-axis distribution of children in the free space.
    pub align: Align,
    /// Main-axis child sizing.
    pub sizing: Sizing,
    /// Where a child sits across the main axis. It stays last: a build without
    /// it reads the rest of a copied rule.
    pub cross: CrossAlign,
}

/// The inset of a frame's content box, one length a side, in board units.
///
/// The sides are named, so none can be read as another. Postcard encodes them
/// in the order `top`, `right`, `bottom`, `left`, as `[f64; 4]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Padding {
    pub top: Px<Board>,
    pub right: Px<Board>,
    pub bottom: Px<Board>,
    pub left: Px<Board>,
}

impl Padding {
    /// No inset.
    pub const ZERO: Self = Self::uniform(Px::<Board>::ZERO);

    /// The same inset on all four sides.
    #[must_use]
    pub const fn uniform(side: Px<Board>) -> Self {
        Self {
            top: side,
            right: side,
            bottom: side,
            left: side,
        }
    }
}
