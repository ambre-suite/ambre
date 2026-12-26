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

/// A colour a part names by its place in the theme of its file. The codec of
/// the workbook or of the deck resolves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeColour {
    /// The six colours of a series, the first one 1.
    Accent(u8),
    Dark,
    Light,
}
