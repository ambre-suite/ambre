// ambre-trame/src/logic/auto_height.rs
// The height a row nobody sized takes from its text (`trame-resize`)
//
// The height is derived on this thread and stored nowhere. A reader writes
// nothing, and two peers have no height to disagree on (`TRAME-UI-273`). The
// document keeps the heights a user or a file set, and those rule.
//
// Only the rows a window serves are measured, and the rows of a PDF export.
// A sheet of any length then costs what its screen costs (`TRAME-UI-264`).

use super::*;
use std::cell::OnceCell;

use ambre_canvas::{Look, TextCache};
use ambre_client_core::NumberForms;
use ambre_core::index::{Len, Span};
use ambre_core::{Flag as _, Wrapping};
use ambre_draw::{FontContext, FontFace, LazyScripts};

use crate::message::Overwide;
use crate::render::{BODY_FONT, CELL_PAD_X, ROW_PAD_Y, cell_font_size};

/// The tallest row a text asks for: 409 points, the bound of Excel. The grid
/// scrolls by whole rows, so the end of a taller one would stay out of reach.
pub(super) const MAX_AUTO_HEIGHT: Px<Doc> = Px::<Doc>::new(409.0 * 96.0 / 72.0);

/// The shaped texts kept between two measures: more than a wide window of
/// wrapped cells holds.
const KEPT_LAYOUTS: ambre_core::Count<ambre_canvas::CachedLayouts> =
    ambre_core::Count::<ambre_canvas::CachedLayouts>::new(4_096);

/// The texts one pass shapes before it hands the rest to the next, so that a
/// key typed meanwhile waits behind a few milliseconds (`TRAME-UI-264`). A row
/// is measured whole, whatever it holds.
const SHAPED_TEXTS: ambre_core::Count<ambre_canvas::CachedLayouts> =
    ambre_core::Count::<ambre_canvas::CachedLayouts>::new(128);

/// The faces and the shaped texts a measure reads.
struct RowMeasurer {
    font_cx: FontContext,
    layouts: TextCache,
}

/// The heights the text asked for, as the last windows served them.
#[derive(Default)]
pub(super) struct AutoHeights {
    /// `None` until the first face lands. Every row then keeps the default.
    measurer: Option<Box<RowMeasurer>>,
    /// The served rows taller than the default.
    tall: HashMap<Pos<Row>, Px<Doc>>,
    /// The sheet and the rows of the last whole window. The re-fetch of a
    /// part of it leaves them as they are.
    served: Option<(Id<Sheet>, Span<Row>)>,
    /// The served rows still to measure, the next one last.
    pending: Vec<Span<Row>>,
    /// The first row a slice moved since the last repaint. The repaint
    /// leaves with the last slice.
    moved: Option<Pos<Row>>,
}

/// The rows a measure answered, and those it left for the next slice.
pub(super) struct Asked {
    /// Each measured row, and the height it asks for. `None` for a row that
    /// keeps the default.
    pub(super) rows: Vec<(Pos<Row>, Option<Px<Doc>>)>,
    /// The rows past the bound of one slice.
    pub(super) rest: Span<Row>,
}

/// What every row of one measure reads, each built on its first use.
struct MeasureContext<'a> {
    forms: NumberForms,
    rows: CellRect,
    conditions: OnceCell<cond_formats::CondTests<'a>>,
}

impl TrameState {
    /// Hand the sheet the faces it measures its rows with. They come from the
    /// application, never from the device, so every member measures alike.
    pub fn load_faces(&mut self, faces: &[FontFace]) {
        if faces.is_empty() {
            return;
        }
        let measurer = self.auto.measurer.get_or_insert_with(|| {
            Box::new(RowMeasurer {
                font_cx: ambre_draw::sealed_font_context(),
                layouts: TextCache::over_held_faces(),
            })
        });
        for face in faces {
            ambre_draw::register_face(&mut measurer.font_cx, face);
        }
        // A text shaped before its face landed holds the wrong glyphs, so the
        // shown rows are measured again (`TRAME-UI-265`).
        measurer.layouts = TextCache::over_held_faces();
        if let Some((_, window)) = self.auto.served {
            self.auto.pending = self.shown_spans(window);
        }
    }

    /// The spans of `window` and of the frozen rows, the first to measure
    /// last. A window starts one screen above the first row on screen, and
    /// those rows move nothing the reader sees: they wait for the others.
    fn shown_spans(&self, window: Span<Row>) -> Vec<Span<Row>> {
        let above = if window.start == Pos::<Row>::ZERO {
            window.start
        } else {
            window.start + Len::<Row>::new(window.end.len_from(window.start).get() / 3)
        };
        vec![
            Span::new(window.start, above),
            Span::new(above, window.end),
            self.frozen_pane(&self.active_sheet).rows.span(),
        ]
    }

    /// Measure the rows of `window` and the frozen rows, before they are
    /// served. What one pass cannot shape is left to
    /// [`measure_slice`](Self::measure_slice).
    pub(super) fn measure_window(&mut self, window: Span<Row>) {
        let part = self.auto.served.as_ref().is_some_and(|(sheet, served)| {
            *sheet == self.active_sheet && served.contains(window.start) && window.end <= served.end
        });
        let mut spans = self.shown_spans(window);
        if part {
            // The rows that wait of the whole window wait still.
            spans.splice(0..0, std::mem::take(&mut self.auto.pending));
        } else {
            let sheet = self.active_sheet.clone();
            if self.auto.served.take().is_some_and(|(was, _)| was != sheet) {
                self.auto.tall.clear();
            }
            // A row whose turn comes later keeps the height it had.
            let frozen = self.frozen_pane(&sheet).rows.span();
            self.auto
                .tall
                .retain(|row, _| window.contains(*row) || frozen.contains(*row));
            self.auto.served = Some((sheet, window));
        }
        self.auto.pending = spans;
        self.measure_pending();
        if !part {
            // The answer carries these heights: no repaint is owed for them.
            self.auto.moved = None;
        }
    }

    /// Whether a shown row waits for its height, or a repaint for the last.
    pub(super) fn measuring(&self) -> bool {
        !self.auto.pending.is_empty() || self.auto.moved.is_some()
    }

    /// Measure the next rows that wait. The last slice answers a re-fetch
    /// when a row moved (`TRAME-UI-264`).
    pub(super) fn measure_slice(&mut self) -> TrameOutcome {
        let indices = self.engine_indices();
        self.engine.compute_all_dirty(&indices);
        self.measure_pending();
        let moved = self.auto.pending.is_empty() && self.auto.moved.take().is_some();
        TrameOutcome::display_only(if moved {
            vec![TrameEvent::DataReset]
        } else {
            vec![]
        })
    }

    /// Measure the rows that wait, as many as one pass shapes.
    fn measure_pending(&mut self) {
        while let Some(rows) = self.auto.pending.pop() {
            let asked = self.asked_heights(rows);
            for (row, height) in asked.rows {
                let before = match height {
                    Some(height) => self.auto.tall.insert(row, height),
                    None => self.auto.tall.remove(&row),
                };
                if before != height {
                    self.auto.moved.get_or_insert(row);
                }
            }
            if !asked.rest.is_empty() {
                self.auto.pending.push(asked.rest);
                return;
            }
        }
    }

    /// `repaint`, or the whole window when the change moved the height of a
    /// served row: every row under it moves too (`TRAME-UI-272`).
    pub(super) fn repaint_with_heights(&mut self, repaint: repaint::Repaint) -> repaint::Repaint {
        let repaint = self.widen_for_cond_formats(repaint);
        match repaint {
            repaint::Repaint::Cells(Some(range)) if self.moves_a_row(range.rows()).is_some() => {
                repaint::Repaint::Whole
            }
            _ => repaint,
        }
    }

    /// The first served row of `rows` that asks for another height than the
    /// one it was served with, or that one pass cannot measure.
    fn moves_a_row(&mut self, rows: Span<Row>) -> Option<Pos<Row>> {
        let served = self.auto.served.as_ref()?.1;
        let frozen = self.frozen_pane(&self.active_sheet).rows.span();
        [served, frozen].into_iter().find_map(|shown| {
            let start = shown.start.max(rows.start);
            let end = shown.end.min(rows.end);
            let asked = self.asked_heights(Span::new(start, end));
            asked
                .rows
                .into_iter()
                .find(|(row, height)| self.auto.tall.get(row) != height.as_ref())
                .map(|(row, _)| row)
                .or_else(|| (!asked.rest.is_empty()).then_some(asked.rest.start))
        })
    }

    /// The height each of `rows` asks for, as far as one pass shapes. `None`
    /// for a row that keeps the default, was sized by hand or is hidden by
    /// the filter. The formula cache must be current.
    pub(super) fn asked_heights(&mut self, rows: Span<Row>) -> Asked {
        let done = Span::new(rows.end, rows.end);
        let Some(last) = rows.last() else {
            return Asked {
                rows: Vec::new(),
                rest: done,
            };
        };
        let Some(mut measurer) = self.auto.measurer.take() else {
            return Asked {
                rows: rows.into_iter().map(|row| (row, None)).collect(),
                rest: done,
            };
        };
        let context = MeasureContext {
            forms: self.shown_forms(),
            rows: CellRect::spanning(
                CellPos::new(rows.start, Pos::<Col>::ZERO),
                CellPos::new(last, crate::LAST_COL),
            ),
            conditions: OnceCell::new(),
        };
        let bound = measurer.layouts.cache_size().plus(SHAPED_TEXTS);
        let mut asked = Vec::new();
        let mut next = rows.start;
        while next < rows.end && measurer.layouts.cache_size() < bound {
            asked.push((next, self.asked_height(&mut measurer, next, &context)));
            next = next.next();
        }
        drop(context);
        measurer.layouts.evict_if_oversized(KEPT_LAYOUTS);
        self.auto.measurer = Some(measurer);
        Asked {
            rows: asked,
            rest: Span::new(next, rows.end),
        }
    }

    /// The width a text that wraps has from `at` to `end`.
    fn text_width(&self, at: CellPos, end: CellPos) -> Px<Doc> {
        let columns = at.col.through(end.col).into_iter();
        let width: Px<Doc> = columns.map(|col| self.col_width(col)).sum();
        (width - CELL_PAD_X * 2.0).max(Px::<Doc>::ZERO)
    }

    /// The height the tallest cell of `row` asks for (`TRAME-UI-272`).
    fn asked_height<'a>(
        &'a self,
        measurer: &mut RowMeasurer,
        row: Pos<Row>,
        context: &MeasureContext<'a>,
    ) -> Option<Px<Doc>> {
        if self.row_heights.contains_key(&row) || self.hidden_rows.contains(&row) {
            return None;
        }
        let mut tallest = 0.0_f32;
        for (at, stored) in self.stored_cells(row) {
            // A block over several rows has room below, so it asks nothing of
            // its first row. A covered cell shows no text.
            let end = self.merges.get(&at).copied().unwrap_or(at);
            if end.row != row || self.covered.contains(&at) {
                continue;
            }
            let style = self.styles.get(&at).unwrap_or(&self.style_base);
            let kind = CellValueKind::from_bool(self.cell_is_numeric(at));
            // A number breaks into no lines, whatever its wrapping
            // (`TRAME-UI-266`).
            let wraps =
                style.wrap == Wrapping::Wrap && style.format.overwide(kind) == Overwide::Cut;
            // One line of the default font is the default height: most cells
            // are answered here, and shape nothing.
            let one_line = |text: &str| {
                !wraps
                    && style.size.is_none_or(|size| size <= BODY_FONT)
                    && style.font.is_none()
                    && !text.contains('\n')
                    && LazyScripts::of_text(text).is_empty()
            };
            if !stored.starts_with('=') && one_line(&stored) {
                continue;
            }
            let text = self.format_display(at, self.cell_text(at), style, &context.forms);
            if text.is_empty() || one_line(&text) {
                continue;
            }
            let bold = self.bold.contains(&at)
                || context
                    .conditions
                    .get_or_init(|| self.cond_tests(context.rows))
                    .style_at(at, &text)
                    .is_some_and(|c| c.style.bold == Weight::Bold);
            let max_width = if wraps {
                self.text_width(at, end)
            } else {
                Px::<Doc>::new(f32::MAX)
            };
            let look = Look {
                weight: Weight::from_bool(bold).into(),
                slant: Slant::from_bool(self.italic.contains(&at)),
                family: style.font.as_ref(),
                word_break: if wraps { style.wrap } else { Wrapping::Clip }.word_break(),
                ..Look::body(cell_font_size(style.size), max_width)
            };
            let shaped = measurer
                .layouts
                .get_or_build(&mut measurer.font_cx, &text, look);
            tallest = tallest.max(shaped.height());
        }
        for (at, title) in self.pivot_titles(row) {
            let look = Look {
                weight: title.weight.into(),
                slant: Slant::from_bool(self.italic.contains(&at)),
                family: title.style.font.as_ref(),
                word_break: title.style.wrap.word_break(),
                ..Look::body(cell_font_size(title.style.size), self.text_width(at, at))
            };
            let text = self.displayed_text(at, &context.forms);
            if text.is_empty() {
                continue;
            }
            let shaped = measurer
                .layouts
                .get_or_build(&mut measurer.font_cx, &text, look);
            tallest = tallest.max(shaped.height());
        }
        let asked = Px::<Doc>::new((tallest + 2.0 * ROW_PAD_Y.get()).ceil()).min(MAX_AUTO_HEIGHT);
        (tallest > 0.0 && asked > ROW_HEIGHT).then_some(asked)
    }

    /// The stored text of each cell `row` holds, read from the index by line.
    /// It costs the cells of the row, never the columns of the sheet.
    fn stored_cells(&self, row: Pos<Row>) -> Vec<(CellPos, loro::LoroStringValue)> {
        let lines = self
            .lines
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(by) = lines.map(SheetRoot::Cells, &self.active_sheet) else {
            return Vec::new();
        };
        self.index
            .rows()
            .elements_at(row)
            .flat_map(|element| by.row(&element).collect::<Vec<_>>())
            .filter_map(|(col, value)| match value {
                LoroValue::String(text) if !text.is_empty() => Some((
                    CellPos::new(row, self.index.cols().pos_of_element(col)?),
                    text.clone(),
                )),
                _ => None,
            })
            .collect()
    }

    /// Give `row` back to the height its text asks for: the height the
    /// document holds is removed (`TRAME-UI-263`). A row nobody sized writes
    /// nothing.
    pub(super) fn fit_row(&mut self, sheet_id: &Id<Sheet>, row: Pos<Row>) -> TrameOutcome {
        if *sheet_id != self.active_sheet || self.row_heights.remove(&row).is_none() {
            return TrameOutcome::display_only(vec![]);
        }
        if let Some(uid) = self.index.row_id(row) {
            let _ = self
                .sheet_map(SheetRoot::RowHeights, &self.active_sheet)
                .delete(&uid.to_key_part());
        }
        self.doc.commit();
        let update = self.flush_delta();
        TrameOutcome {
            display: vec![TrameEvent::DataReset],
            update,
            ephemeral: None,
        }
    }

    /// The height `row` was last served with, when its text asked for it.
    pub(super) fn served_height(&self, row: Pos<Row>) -> Option<Px<Doc>> {
        self.auto.tall.get(&row).copied()
    }
}

/// The unit tests of the automatic heights.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "auto_height_tests.rs"]
pub(super) mod tests;
