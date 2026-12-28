//! The place of an object among the lines of now.

use ambre_core::index::{Len, Pos};
use ambre_core::{Point, Size};

use super::record::{Corner, FloatingRecord};
use crate::logic::following::FollowingRange;
use crate::logic::hash::HashMap;
use crate::logic::metrics::{COL_SIZES, ROW_SIZES};
use crate::logic::{Doc, Px, TrameState};
use crate::message::{CellPos, CellRect, Col, FLOATING_SIDES, FloatingPlace, Row};

/// The size of an object that stores none a reader can use.
const DEFAULT_SIZE: Size<Px<Doc>> = Size::new(Px::new(480.0), Px::new(290.0));

/// `size` within [`FLOATING_SIDES`].
pub(super) fn sound_size(size: Option<Size<Px<Doc>>>) -> Size<Px<Doc>> {
    let side = |side: Px<Doc>| {
        Px::<Doc>::new(
            side.get()
                .clamp(*FLOATING_SIDES.start(), *FLOATING_SIDES.end()),
        )
    };
    size.filter(|size| size.width.is_finite() && size.height.is_finite())
        .map_or(DEFAULT_SIZE, |size| {
            Size::new(side(size.width), side(size.height))
        })
}

/// An inset, never outside of what one cell can hold.
pub(super) fn sound_inset(inset: Point<Px<Doc>>) -> Point<Px<Doc>> {
    let along = |by: Px<Doc>| {
        if by.is_finite() {
            Px::<Doc>::new(by.get().clamp(0.0, *FLOATING_SIDES.end()))
        } else {
            Px::<Doc>::ZERO
        }
    };
    Point::new(along(inset.x), along(inset.y))
}

impl TrameState {
    /// The corner of `place` on the active sheet, as the document holds it.
    pub(super) fn corner_of(&self, place: &FloatingPlace) -> Corner {
        let inset = sound_inset(place.inset);
        let of_cell = self.point_of(place.cell);
        Corner {
            cell: FollowingRange::over(CellRect::cell(place.cell), &self.index),
            inset,
            at: Point::new(of_cell.x + inset.x, of_cell.y + inset.y),
        }
    }

    /// Where `record` stands on the active sheet. Its corner stands at the
    /// point it was written at once its cell is gone.
    pub(super) fn floating_place(&self, record: &FloatingRecord) -> FloatingPlace {
        let size = sound_size(record.size);
        let Some(corner) = &record.corner else {
            return FloatingPlace {
                cell: CellPos::ORIGIN,
                inset: Point::new(Px::<Doc>::ZERO, Px::<Doc>::ZERO),
                size,
            };
        };
        if let Some(rect) = corner.cell.place(&self.index) {
            return FloatingPlace {
                cell: rect.top_left,
                inset: sound_inset(corner.inset),
                size,
            };
        }
        let cell = self.cell_at(corner.at);
        let of_cell = self.point_of(cell);
        FloatingPlace {
            cell,
            inset: sound_inset(Point::new(corner.at.x - of_cell.x, corner.at.y - of_cell.y)),
            size,
        }
    }

    /// The last row and the last column an object of the active sheet covers.
    pub(in crate::logic) fn floating_extent(&self) -> Option<CellPos> {
        let ends = self
            .floating_records(&self.active_sheet)
            .into_iter()
            .map(|(_, record)| {
                let place = self.floating_place(&record);
                let corner = self.point_of(place.cell);
                // Half a pixel short, for an object that ends where a cell does.
                let end = |corner: Px<Doc>, inset: Px<Doc>, side: Px<Doc>| {
                    Px::<Doc>::new((corner + inset + side).get() - 0.5)
                };
                self.cell_at(Point::new(
                    end(corner.x, place.inset.x, place.size.width),
                    end(corner.y, place.inset.y, place.size.height),
                ))
            });
        ends.reduce(|a, b| CellPos::new(a.row.max(b.row), a.col.max(b.col)))
    }

    /// The top-left corner of `cell` on the active sheet, from the sizes the
    /// document holds.
    fn point_of(&self, cell: CellPos) -> Point<Px<Doc>> {
        let along = |lines: u32, default: Px<Doc>, resized: f64| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a length on a sheet, whose far end needs no exact pixel"
            )]
            Px::<Doc>::new((f64::from(lines) * f64::from(default.get()) + resized) as f32)
        };
        let hidden = self.hidden_rows.iter().filter(|row| **row < cell.row);
        let hidden: f64 = hidden
            .map(|row| {
                let height = self.row_heights.get(row).copied();
                f64::from(height.unwrap_or(ROW_SIZES.default).get())
            })
            .sum();
        Point::new(
            along(
                cell.col.get(),
                COL_SIZES.default,
                resized_before(&self.col_widths, cell.col, COL_SIZES.default),
            ),
            along(
                cell.row.get(),
                ROW_SIZES.default,
                resized_before(&self.row_heights, cell.row, ROW_SIZES.default) - hidden,
            ),
        )
    }

    /// The cell of the active sheet that holds `point`, the last one past the
    /// grid and the first one before it.
    pub(super) fn cell_at(&self, point: Point<Px<Doc>>) -> CellPos {
        let col = last_before(crate::LAST_COL, |col| {
            self.point_of(CellPos::new(Pos::ZERO, col)).x <= point.x
        });
        let row = last_before(crate::LAST_ROW, |row| {
            self.point_of(CellPos::new(row, Pos::ZERO)).y <= point.y
        });
        CellPos::new(row, col)
    }

    /// The place `by` lines and columns past `place`, for a copy of it.
    pub(super) fn beside(&self, place: &FloatingPlace) -> FloatingPlace {
        FloatingPlace {
            cell: CellPos::new(
                (place.cell.row + Len::<Row>::ONE).min(crate::LAST_ROW),
                (place.cell.col + Len::<Col>::ONE).min(crate::LAST_COL),
            ),
            ..*place
        }
    }
}

/// What the resized lines before `end` add to the length of lines of the
/// size `default`.
fn resized_before<A: ambre_core::index::Axis>(
    sizes: &HashMap<Pos<A>, Px<Doc>>,
    end: Pos<A>,
    default: Px<Doc>,
) -> f64 {
    let before = sizes.iter().filter(|(line, _)| **line < end);
    before
        .map(|(_, size)| f64::from(size.get()) - f64::from(default.get()))
        .sum()
}

/// The last line up to `last` that `holds`, which holds up to some line and
/// never past it. The first line when none does.
fn last_before<A: ambre_core::index::Axis>(last: Pos<A>, holds: impl Fn(Pos<A>) -> bool) -> Pos<A> {
    let (mut low, mut high) = (Pos::<A>::ZERO, last);
    while low < high {
        let middle = low.midpoint(high).next();
        if holds(middle) {
            low = middle;
        } else {
            let Some(before) = middle.prev() else {
                break;
            };
            high = before;
        }
    }
    low
}
