//! The objects that float over the cells of a sheet (`trame-schema`): what the
//! user does to one, and what the view draws.
//!
//! A chart and a picture take the same place, the same order and the same
//! commands.

use ambre_chart::{
    ChartChoices, ChartSetting, ChartText, Drawing, SeriesLook, SeriesSetting, SeriesSlot,
};
use ambre_client_core::{FileBytes, NumberForms};
use ambre_core::id::{ChartLine, Floating, Id, Sheet};
use ambre_core::index::Pos;
use ambre_core::{ContentHash, Doc, Payload, Point, Px, Size, Validated};

use super::{CellPos, CellRect, CellStyle};

/// The smallest and the largest side of an object. A peer writes the size, so
/// a read brings it back inside.
pub const FLOATING_SIDES: std::ops::RangeInclusive<f32> = 24.0..=4_096.0;

/// Where an object stands: its corner, held by a cell, and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingPlace {
    /// The cell its top-left corner stands in.
    pub cell: CellPos,
    /// How far the corner stands from the corner of that cell.
    pub inset: Point<Px<Doc>>,
    pub size: Size<Px<Doc>>,
}

/// Where the corner of a new picture stands. Its file gives the size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureSpot {
    pub cell: CellPos,
    /// How far the corner stands from the corner of that cell.
    pub inset: Point<Px<Doc>>,
}

/// Which lines of a range are the series of its chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SeriesIn {
    #[default]
    Columns,
    Rows,
}

ambre_core::define_flag! {
    /// Whether an end line of a range holds names, or values as any other.
    pub enum LineNames {
        Values,
        Names,
    }

    /// Whether a chart shows a line of its range.
    pub enum SeriesShown {
        Hidden,
        Shown,
    }
}

/// What the first lines of a range hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartHeads {
    /// The first cell of each series: its name.
    pub series: LineNames,
    /// The first line beside the series: the labels, or the X of a scatter.
    pub places: LineNames,
}

/// A range a user gives a chart.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSource {
    pub range: CellRect,
    pub series_in: SeriesIn,
    pub heads: ChartHeads,
}

/// How an object follows the cells under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CornerTie {
    /// It moves with its corner cell and keeps its size.
    #[default]
    Moves,
    /// As [`Self::Moves`] here. Excel also resizes it, so the export says so.
    MovesAndSizes,
    /// Excel leaves it in place when a line moves. The export says so.
    Fixed,
}

/// The end of the stack an object goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackEnd {
    Front,
    Back,
}

/// One change to a series.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesChange {
    Look(SeriesSetting),
    Shown(SeriesShown),
}

/// What a user does to the objects of a sheet.
#[derive(Clone, PartialEq)]
pub enum FloatingWrite {
    /// A chart of `range`, its kind proposed from the cells.
    AddChart {
        range: CellRect,
        place: FloatingPlace,
    },
    /// Store each file and stand its picture at `at`, all in one step of the
    /// history once every one is stored.
    AddPictures {
        at: PictureSpot,
        files: Vec<Payload<FileBytes>>,
    },
    /// Store the picture a pasted page holds, and stand it at `at`.
    PastePicture {
        at: PictureSpot,
        html: String,
    },
    /// A move, a resize, or both.
    Place {
        id: Id<Floating>,
        place: FloatingPlace,
    },
    Stack {
        id: Id<Floating>,
        to: StackEnd,
    },
    /// The text a screen reader hears. An empty one is none.
    Describe {
        id: Id<Floating>,
        text: String,
    },
    /// Each setting of one gesture, in one step of the history.
    Set {
        id: Id<Floating>,
        settings: Vec<ChartSetting>,
    },
    Series {
        id: Id<Floating>,
        series: Id<ChartLine>,
        change: SeriesChange,
    },
    /// One setting of each of `series`, in one step of the history.
    EverySeries {
        id: Id<Floating>,
        series: Vec<Id<ChartLine>>,
        setting: SeriesSetting,
    },
    /// The order of the series, every one of them named.
    Order {
        id: Id<Floating>,
        order: Vec<Id<ChartLine>>,
    },
    Source {
        id: Id<Floating>,
        source: ChartSource,
    },
    /// A copy, a little lower and to the right.
    Duplicate {
        id: Id<Floating>,
    },
    Remove {
        id: Id<Floating>,
    },
    /// Copy the chart as [`CopyChart`](super::TrameCommand::CopyChart) does,
    /// then delete it.
    Cut {
        ticket: ambre_bus::CopyTicket,
        id: Id<Floating>,
    },
    /// Bring back the chart cut or copied under `ticket`: beside `near`, or
    /// with its corner on the cell `at`.
    Paste {
        ticket: ambre_bus::CopyTicket,
        near: Option<Id<Floating>>,
        at: CellPos,
    },
}

/// No text a user wrote reaches a log.
impl std::fmt::Debug for FloatingWrite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (name, id) = match self {
            Self::AddChart { range, .. } => {
                return f.debug_tuple("AddChart").field(range).finish();
            }
            Self::AddPictures { at, files } => {
                return f
                    .debug_tuple("AddPictures")
                    .field(at)
                    .field(&files.len())
                    .finish();
            }
            Self::PastePicture { at, .. } => {
                return f.debug_tuple("PastePicture").field(at).finish();
            }
            Self::Paste { ticket, at, .. } => {
                return f.debug_tuple("Paste").field(ticket).field(at).finish();
            }
            Self::Cut { id, .. } => ("Cut", id),
            Self::Place { id, .. } => ("Place", id),
            Self::Stack { id, .. } => ("Stack", id),
            Self::Describe { id, .. } => ("Describe", id),
            Self::Set { id, .. } => ("Set", id),
            Self::Series { id, .. } => ("Series", id),
            Self::EverySeries { id, .. } => ("EverySeries", id),
            Self::Order { id, .. } => ("Order", id),
            Self::Source { id, .. } => ("Source", id),
            Self::Duplicate { id } => ("Duplicate", id),
            Self::Remove { id } => ("Remove", id),
        };
        f.debug_tuple(name).field(id).finish()
    }
}

/// Where the range of a chart stands today.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceView {
    pub sheet: Id<Sheet>,
    pub source: ChartSource,
}

/// One line of the range, as the panel lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesView {
    pub id: Id<ChartLine>,
    pub name: Validated<ChartText>,
    /// Its line in the range, which picks the colour the theme gives it.
    pub slot: Pos<SeriesSlot>,
    pub look: SeriesLook,
    pub shown: SeriesShown,
}

/// The formats the figures of a chart follow, each taken from the first
/// number that reads against its axis, or set by the user.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FigureStyles {
    pub across: CellStyle,
    pub main: CellStyle,
    pub second: CellStyle,
    /// The decimal mark and the groups of the workbook.
    pub forms: NumberForms,
    /// The symbol of a currency that names no code of its own.
    pub currency: &'static str,
}

/// A chart as the view draws it and the panel lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartView {
    pub choices: ChartChoices,
    /// `None` once no line of the range is left: the chart asks for another.
    pub source: Option<SourceView>,
    /// In the order the chart shows them.
    pub series: Vec<SeriesView>,
    pub drawing: Drawing,
    pub styles: FigureStyles,
    /// The first cell whose text or error is a missing point (`CHART-014`).
    pub unread: Option<CellPos>,
}

/// What an object holds.
#[derive(Clone, Debug, PartialEq)]
pub enum FloatingBody {
    Chart(Box<ChartView>),
    /// The address of the file of a picture, `None` for one no build wrote.
    Picture(Option<Validated<ContentHash>>),
    /// A kind a later build writes. Its frame stands, and nothing is lost.
    Later,
}

/// One object of a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct FloatingView {
    pub id: Id<Floating>,
    pub place: FloatingPlace,
    pub description: String,
    pub body: FloatingBody,
}

/// The objects of the active sheet, as the view keeps them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FloatingSheet {
    /// Every object, from the back to the front.
    pub order: Vec<Id<Floating>>,
    /// The objects whose drawing changed since the last answer.
    pub changed: Vec<FloatingView>,
    /// The object the command just made, for the view to select.
    pub made: Option<Id<Floating>>,
}
