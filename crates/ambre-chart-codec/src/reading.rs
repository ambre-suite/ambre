//! What a read of a chart part answers.

use ambre_chart::{ChartLoss, FileChart, ForeignKind};

/// A chart part, read.
#[derive(Clone, Debug, PartialEq)]
pub enum Reading {
    /// The chart, and each thing it lacks beside the file, once.
    Chart {
        chart: Box<FileChart>,
        losses: Vec<ChartLoss>,
    },
    /// A kind Ambre does not draw.
    Foreign(ForeignKind),
}

/// The most values one series keeps. A part can count four billion points
/// and name one, so the count it writes is no size to trust.
pub(crate) const MAX_POINTS: usize = 100_000;

/// A colour a part names by its place in the theme of its file. The codec of
/// the workbook or of the deck resolves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeColour {
    /// The six colours of a series, the first one 1.
    Accent(u8),
    Dark,
    Light,
}
