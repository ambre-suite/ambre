//! The editor drawn in its local frame, under whatever transform the caller
//! pushed. The band and the caret are paths, so they follow a rotation.

use super::kinds::Caret;
use super::state::{TextEditor, laid_on};
use ambre_core::Byte;
use ambre_core::index::Span;
use ambre_draw::{
    Affine, BezPath, BoundingBox, Brush, Color, DrawSurface, Point, PositionedLayoutItem, Rect,
};
use parley::{Affinity, Cursor, Layout, Selection};

impl TextEditor {
    /// Draw the selection band, glyphs and caret at `origin` (screen space). The
    /// editor's local coordinates are offset by `origin`. `selection` is the base
    /// selection tint, drawn at 30% alpha behind the text. `caret` gates the
    /// blinking caret bar, which the caller toggles on a timer. The caret takes
    /// the style colour, not a theme caret. The body ink is fixed, such as a
    /// sticky's dark ink on a light card, so a theme caret could be invisible
    /// against it.
    ///
    /// Everything is drawn in the editor's local (origin-relative) frame. A
    /// caller can rotate the whole overlay by pushing a transform on the surface
    /// before calling (Toile rotated elements). The selection band and caret use
    /// `fill_path` (not `fill_rect`) precisely so they follow such a rotation --
    /// `fill_rect` only maps an axis-aligned bounding box. Call after
    /// [`flush`](Self::flush).
    pub fn render<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        origin: Point,
        selection: Color,
        caret: Caret,
    ) {
        let dx = origin.x;
        let dy = origin.y;

        // The tint of each span, then the selection band, behind the text.
        // With spans, every geometry is read from their layout (`CANVAS-078`).
        let sel = Brush::Solid(selection.with_alpha(0.30));
        let band = match &self.styled {
            Some(styled) => {
                let layout = &styled.layout;
                for span in &self.spans {
                    let Some(tint) = span.background else {
                        continue;
                    };
                    let tint = Brush::Solid(tint);
                    for (bb, _line) in covered(layout, span.range).geometry(layout) {
                        surface.fill_path(&rect_path(offset_box(bb, origin)), &tint);
                    }
                }
                laid_on(self.editor.raw_selection(), layout).geometry(layout)
            }
            None => self.editor.selection_geometry(),
        };
        for (bb, _line) in band {
            surface.fill_path(&rect_path(offset_box(bb, origin)), &sel);
        }

        // Glyph runs, each in the ink of its own style.
        let brush = Brush::Solid(self.style.color);
        // The text each layout was built from: the spans' snapshot, or the
        // editor's whole buffer, the composition included (`PDF-005`).
        let layout = match &self.styled {
            Some(styled) => Some((&styled.layout, styled.text.as_str())),
            None => self
                .editor
                .try_layout()
                .map(|layout| (layout, self.editor.raw_text())),
        };
        if let Some((layout, text)) = layout {
            for line in layout.lines() {
                for item in line.items() {
                    let PositionedLayoutItem::GlyphRun(run) = item else {
                        continue;
                    };
                    let tx = dx + run.offset() as f64;
                    let ty = dy + run.baseline() as f64;
                    let ink = &run.style().brush;
                    surface.draw_glyphs(
                        &run,
                        ambre_draw::LayoutText::whole(text),
                        ink,
                        Affine::translate((tx, ty)),
                    );

                    // Underline decoration. parley underlines the IME preedit
                    // range itself, through a `StyleProperty::Underline` on the
                    // composing text. Drawing the run's underline here restores
                    // the IME preedit hint that `draw_glyphs` alone drops. Drawn
                    // as a thin filled rect (not `stroke_line`) so it follows a
                    // caller rotation like the glyphs and caret. Placed 2px below
                    // the baseline, matching the static cell decoration.
                    if run.style().underline.is_some() {
                        let adv = run.advance() as f64;
                        let uy = ty + 2.0;
                        let bar = Rect::new(tx, uy, tx + adv, uy + 1.0);
                        surface.fill_path(&rect_path(bar), ink);
                    }
                    // A span's strikethrough, in the run's ink, where the
                    // pinned one below would draw it.
                    if run.style().strikethrough.is_some() {
                        let sy = ty - run.run().font_size() as f64 * 0.3;
                        let bar = Rect::new(tx, sy, tx + run.advance() as f64, sy + 1.0);
                        surface.fill_path(&rect_path(bar), ink);
                    }
                    // Pinned decorations from the host's own style
                    // (`TOILE-UI-187`): the committed body's underline and
                    // strikethrough, drawn in the body ink. Entering edit does
                    // not drop them. Pinned spans state their own.
                    let pinned = self.spans.is_empty();
                    let underlined =
                        pinned && self.style.underline == ambre_core::Underline::Underlined;
                    let struck =
                        pinned && self.style.strikethrough == ambre_core::Strikethrough::Struck;
                    if underlined || struck {
                        let adv = run.advance() as f64;
                        let font_size = run.run().font_size() as f64;
                        let mut bar_at = |ay: f64| {
                            let bar = Rect::new(tx, ay, tx + adv, ay + 1.0);
                            surface.fill_path(&rect_path(bar), &brush);
                        };
                        if underlined {
                            bar_at(ty + 2.0);
                        }
                        if struck {
                            bar_at(ty - font_size * 0.3);
                        }
                    }
                }
            }
        }

        // Caret bar (blinking: only on the "on" half of the cycle).
        if caret == Caret::Shown
            && let Some(bb) = self.caret_local()
        {
            surface.fill_path(&rect_path(offset_box(bb, origin)), &brush);
        }
    }
}

/// The selection that covers the bytes `range` of `layout`.
fn covered(layout: &Layout<Brush>, range: Span<Byte>) -> Selection {
    Selection::new(
        Cursor::from_byte_index(layout, range.start.to_usize(), Affinity::Downstream),
        Cursor::from_byte_index(layout, range.end.to_usize(), Affinity::Upstream),
    )
}

/// Translate a parley `BoundingBox` (local editor space) into a screen `Rect`.
fn offset_box(bb: BoundingBox, origin: Point) -> Rect {
    let (dx, dy) = (origin.x, origin.y);
    Rect::new(bb.x0 + dx, bb.y0 + dy, bb.x1 + dx, bb.y1 + dy)
}

/// A closed rectangle as a `BezPath`, so a filled rect follows the surface
/// transform stack (including rotation) instead of collapsing to its AABB.
fn rect_path(r: Rect) -> BezPath {
    let mut p = BezPath::new();
    p.move_to((r.x0, r.y0));
    p.line_to((r.x1, r.y0));
    p.line_to((r.x1, r.y1));
    p.line_to((r.x0, r.y1));
    p.close_path();
    p
}
