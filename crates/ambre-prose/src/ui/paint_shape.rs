//! Shaping what a frame draws before it paints. That covers the paragraphs a
//! draft or a split changes, the list markers, and the runs a page needs again.

use crate::logic::layout::measure::{EffectiveStyle, shape_draft};
use crate::logic::layout::run::{ParleyRunData, RunChar, ShapedRun};
use crate::message::BlockId;
use crate::ui::state::ProseUiState;
use ambre_core::Byte;
use ambre_core::index::{Len, Pos};

impl ProseUiState {
    /// Shape again the paragraphs the draft or a split changes
    /// (`PROSE-UI-201`), and the composition, on the contexts of the thread
    /// that paints.
    ///
    /// A paragraph shaped here is drawn in place of its run until a layout
    /// carries what it shows. Paragraphs already shaped from the same state
    /// are kept.
    pub fn shape_draft(
        &mut self,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<ambre_draw::ParleyBrush>,
    ) {
        self.shape_provisional(font_cx, layout_cx);
        self.shape_markers(font_cx, layout_cx);
        // The composition is shaped apart: it sits at the caret, wherever the
        // draft is (`PROSE-UI-142`).
        let compose = self
            .cursor
            .filter(|_| !self.composing.is_empty())
            .map(|cursor| {
                let at = self.to_laid(cursor.block_id, cursor.offset);
                (cursor.block_id, at, self.composing.clone())
            });
        let kept = self.compose_shape.take();
        self.compose_shape = self.reshape(kept, compose, font_cx, layout_cx);
    }

    /// Shape the marker of every list item the layout carries, in the style
    /// of its item and the look of its first character. That look is its
    /// face, its size and its colour, never a line or a highlight. A shape made for the same
    /// text, style and look is kept.
    fn shape_markers(
        &mut self,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<ambre_draw::ParleyBrush>,
    ) {
        let mut kept = std::mem::take(&mut self.marker_shapes);
        let mut shapes = std::collections::HashMap::with_capacity(self.shaped.markers.len());
        for (id, (text, at)) in &self.shaped.markers {
            let Some(run) = self.shaped.blocks.get(id) else {
                continue;
            };
            let data = run.data();
            let Some(style) = data.style().cloned() else {
                continue;
            };
            let first = if data.len().is_zero() {
                Pos::<RunChar>::ZERO
            } else {
                Pos::<RunChar>::from_usize(1)
            };
            let marks = [crate::logic::layout::measure::MarkedSpan {
                start: Pos::<Byte>::ZERO,
                end: Len::<Byte>::of(text.len()).as_end(),
                underline: ambre_core::Underline::default(),
                strike: ambre_core::Strikethrough::default(),
                highlight: None,
                ..data.marks_before(first)
            }];
            // A shape is kept while its item keeps its own: an item shaped
            // again, as a face that arrives shapes it, takes its marker along.
            if let Some(old) = kept.remove(id)
                && old.text == *text
                && old.source.is_same(run)
                && old.run.data().style() == Some(&style)
                && old.run.data().marks() == marks
            {
                shapes.insert(*id, super::state::MarkerShape { at: *at, ..old });
                continue;
            }
            let layout = shape_draft(font_cx, layout_cx, (text, &marks), &style);
            let shaped = ShapedRun::marked(text, layout, &style, &marks);
            shapes.insert(
                *id,
                super::state::MarkerShape {
                    text: text.clone(),
                    run: shaped,
                    at: *at,
                    source: run.clone(),
                },
            );
        }
        self.marker_shapes = shapes;
    }

    /// Shape a text typed at `at` in the style of its block and the marks
    /// before `at`. A shape already made for the same text is kept.
    fn reshape(
        &self,
        kept: Option<(String, ShapedRun)>,
        wanted: Option<(BlockId, Pos<RunChar>, String)>,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<ambre_draw::ParleyBrush>,
    ) -> Option<(String, ShapedRun)> {
        let (block, at, text) = wanted?;
        let run = self.run_of(block);
        let style = run
            .and_then(ParleyRunData::style)
            .cloned()
            .unwrap_or_else(|| {
                EffectiveStyle::from_parts(
                    &crate::logic::document::DocDefaults::default(),
                    &crate::message::ParagraphStyle::default(),
                    ambre_core::Weight::Regular,
                )
            });
        // Typed after a marked span, the text lands in it (`PROSE-UI-208`).
        let marks = [crate::logic::layout::measure::MarkedSpan {
            start: Pos::<Byte>::ZERO,
            end: Len::<Byte>::of(text.len()).as_end(),
            ..run.map(|run| run.marks_before(at)).unwrap_or_default()
        }];
        // A shape is kept only in the style and the marks it was made in: the
        // same text typed elsewhere is shaped again (`PROSE-UI-200`).
        if let Some(kept) = kept
            && kept.0 == text
            && kept.1.data().style() == Some(&style)
            && kept.1.data().marks() == marks
        {
            return Some(kept);
        }
        let layout = shape_draft(font_cx, layout_cx, (&text, &marks), &style);
        let run = ShapedRun::marked(&text, layout, &style, &marks);
        Some((text, run))
    }
}
