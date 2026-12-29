//! The objects that float over the cells of a sheet: charts and pictures.

use ambre_chart::FileChart;
use ambre_core::index::Pos;
use ambre_core::{Doc, Point, Px, Size};
use serde::{Deserialize, Serialize};

use crate::cellref::{CellRef, Col, Row};
use crate::model::Sheet;
use crate::picture::MediaSlot;

/// The charts a workbook holds so far, each named by its number.
#[cfg(feature = "codec")]
pub(crate) enum WrittenCharts {}

#[cfg(feature = "codec")]
impl ambre_core::NarrowCount for WrittenCharts {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WrittenCharts");
}

/// The objects a workbook holds so far, each named by its number.
#[cfg(feature = "codec")]
pub(crate) enum WrittenObjects {}

#[cfg(feature = "codec")]
impl ambre_core::NarrowCount for WrittenObjects {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WrittenObjects");
}

/// What the writers of the sheets share: how many objects the package holds,
/// and the parts of the picture files.
#[cfg(feature = "codec")]
pub(crate) struct WrittenParts {
    pub(crate) objects: ambre_core::Count<WrittenObjects>,
    pub(crate) charts: ambre_core::Count<WrittenCharts>,
    pub(crate) media: crate::picture::WrittenMedia,
}

#[cfg(feature = "codec")]
impl WrittenParts {
    pub(crate) const fn new(media: crate::picture::WrittenMedia) -> Self {
        Self {
            objects: ambre_core::Count::ZERO,
            charts: ambre_core::Count::ZERO,
            media,
        }
    }
}

/// One object over the cells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Floating {
    pub anchor: Anchor,
    /// What a reader hears in place of the drawing, empty when the file holds
    /// no such text.
    pub description: String,
    pub kind: FloatingKind,
}

/// What an object draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FloatingKind {
    Chart(Box<FileChart>),
    /// A picture, by the place of its file in the workbook.
    Picture(Pos<MediaSlot>),
}

/// A corner of an object: a cell, and a place inside it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Corner {
    pub cell: CellRef,
    pub inset: Point<Px<Doc>>,
}

/// How an object holds to the cells under it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Anchor {
    /// It moves with the cell of its corner, and keeps its size.
    Corner { from: Corner, size: Size<Px<Doc>> },
    /// It spans two corners. The size follows the columns and the rows of the
    /// file, and `tie` says what a later edit does to it.
    Between { from: Corner, to: Corner, tie: Tie },
    /// It holds to no cell.
    Page {
        at: Point<Px<Doc>>,
        size: Size<Px<Doc>>,
    },
}

/// What an edit of the lines under an object does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tie {
    /// The object moves and resizes with its cells, as Excel does unasked.
    #[default]
    MovesAndSizes,
    Moves,
    Stays,
}

/// The size a line takes when the sheet sets none: that of Excel at its
/// default font.
const COLUMN: Px<Doc> = Px::new(64.0);
const ROW: Px<Doc> = Px::new(20.0);

impl Sheet {
    /// The place of `corner` on the sheet, from its first cell.
    #[must_use]
    pub fn place_of(&self, corner: Corner) -> Point<Px<Doc>> {
        let left = self.left_of(corner.cell.col) + corner.inset.x;
        Point::new(left, self.top_of(corner.cell.row) + corner.inset.y)
    }

    /// The size of an object at `anchor`, as the lines of the sheet stand.
    #[must_use]
    pub fn size_of(&self, anchor: &Anchor) -> Size<Px<Doc>> {
        match *anchor {
            Anchor::Corner { size, .. } | Anchor::Page { size, .. } => size,
            Anchor::Between { from, to, .. } => {
                let (from, to) = (self.place_of(from), self.place_of(to));
                let along = |from: Px<Doc>, to: Px<Doc>| Px::new((to - from).get().max(1.0));
                Size::new(along(from.x, to.x), along(from.y, to.y))
            }
        }
    }

    /// `anchor` on the cell its first corner stands in. LibreOffice names the
    /// cell of the corner it turned, which the box starts before.
    #[cfg(feature = "codec")]
    pub(crate) fn settled(&self, mut anchor: Anchor) -> Anchor {
        if let Anchor::Corner { from, .. } | Anchor::Between { from, .. } = &mut anchor {
            // A rounded length may start a hair before its own cell.
            let within = |side: Px<Doc>| side.get() > -1.0;
            if within(from.inset.x) && within(from.inset.y) {
                let zero = Px::new(0.0);
                let inset = from.inset;
                from.inset = Point::new(inset.x.max(zero), inset.y.max(zero));
            } else {
                *from = self.corner_at(self.place_of(*from));
            }
        }
        anchor
    }

    /// The cell that holds the point `at` of the sheet, and the place inside it.
    #[cfg(feature = "codec")]
    pub(crate) fn corner_at(&self, at: Point<Px<Doc>>) -> Corner {
        let col = last_before(crate::cellref::LAST_COL, |col| self.left_of(col) <= at.x);
        let row = last_before(crate::cellref::LAST_ROW, |row| self.top_of(row) <= at.y);
        let inside = |at: Px<Doc>, from: Px<Doc>| Px::new((at - from).get().max(0.0));
        Corner {
            cell: CellRef { row, col },
            inset: Point::new(
                inside(at.x, self.left_of(col)),
                inside(at.y, self.top_of(row)),
            ),
        }
    }

    fn left_of(&self, col: Pos<Col>) -> Px<Doc> {
        let mut left = COLUMN * col.get() as f32;
        for run in self.column_widths.iter().filter(|run| run.first < col) {
            let end = col.get().min(run.last.get().saturating_add(1));
            let columns = end.saturating_sub(run.first.get());
            left += (run.width - COLUMN) * columns as f32;
        }
        left
    }

    fn top_of(&self, row: Pos<Row>) -> Px<Doc> {
        let mut top = ROW * row.get() as f32;
        for sized in self.row_heights.iter().filter(|sized| sized.row < row) {
            top += sized.height - ROW;
        }
        top
    }
}

/// The last line up to `last` that `holds`, which holds up to some line and
/// never past it. The first line when none does.
#[cfg(feature = "codec")]
fn last_before<A: ambre_core::index::Axis>(last: Pos<A>, holds: impl Fn(Pos<A>) -> bool) -> Pos<A> {
    let (mut low, mut high) = (0, last.get());
    while low < high {
        let middle = high - (high - low) / 2;
        if holds(Pos::new(middle)) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    Pos::new(low)
}
