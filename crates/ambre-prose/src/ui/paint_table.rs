//! The cells of a table, each with its fill, its border and its blocks. A
//! fragment that runs on draws its header rows again (`PROSE-UI-482`).

use super::*;

/// Which cells of a table a drawing takes: all, or the header rows alone,
/// drawn again above a fragment that runs on (`PROSE-UI-482`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeadOnly {
    All,
    Head,
}

impl ProseUiState {
    /// The cells of a table, each with its fill, its border and its blocks.
    /// A merged region is one cell and is drawn once; a covered cell is not
    /// in the shape, so nothing is drawn for it (`PROSE-UI-147`). The text
    /// sits inside the padding, at the cell's vertical alignment
    /// (`PROSE-UI-180`).
    pub(super) fn table_cells(
        &self,
        frame: &mut Frame,
        (table, range, rows): (
            &TableShape,
            Option<ambre_bus::app::grid::CellRect>,
            HeadOnly,
        ),
        origin: Point,
        clip: Rect,
        page_top: Px<Surface>,
    ) -> Vec<CellPaint> {
        let mut cells = Vec::with_capacity(table.cells.len().to_usize());
        let head_end = table.header_rows.as_end();
        for cell in &table.cells {
            if rows == HeadOnly::Head && cell.rows.end > head_end {
                continue;
            }
            let Some(cell_box) = cell_frame(table, cell) else {
                continue;
            };
            let (left, top_y) = (origin.x, origin.y);
            let bounds = Rect::new(
                left + f64::from(cell_box.x0.get()),
                top_y + f64::from(cell_box.y0.get()),
                left + f64::from(cell_box.x1.get()),
                top_y + f64::from(cell_box.y1.get()),
            );
            let mut blocks = Vec::with_capacity(cell.blocks.len().to_usize());
            for (block, y, run) in &cell.blocks {
                let placed = Placed {
                    origin: Point::new(
                        left + f64::from((cell_box.text_x + run.data().indent()).get()),
                        top_y + f64::from((cell_box.text_y + *y).get()),
                    ),
                    clip: bounds.intersect(clip),
                };
                let id = block_id(*block);
                blocks.push(self.block_paint(
                    frame,
                    id,
                    run.clone(),
                    placed,
                    page_top,
                    (LocalCaret::Shown, RemoteCarets::Hidden),
                ));
            }
            let at = ambre_bus::app::grid::CellPos::new(cell.rows.start, cell.cols.start);
            cells.push(CellPaint {
                style: cell.style,
                bounds,
                blocks,
                // A range holds each region it touches whole, so its first
                // cell says whether the region is in (`PROSE-FEAT-434`).
                tint: CellTint::from_bool(range.is_some_and(|rect| rect.contains(at))),
            });
        }
        cells
    }
}
