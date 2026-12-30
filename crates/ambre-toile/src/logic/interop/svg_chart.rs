//! The drawing of a chart as SVG shapes (`toile-import-export` section 3).
//!
//! The painter of the screen draws the chart into a list of calls, and each
//! call becomes one shape. Every point is written in world units, so the
//! drawing carries no transform of its own.

use std::fmt::Write as _;

use ambre_chart::ChartPage;
use ambre_core::{Flag as _, Px, Rgba, Surface, Weight};
use ambre_draw::list::{DrawOp, PrintGlyph};
use kurbo::{Affine, BezPath, PathEl, Point, Size};

use super::ExportElement;
use super::svg_export::{PaintAttribute, SvgPaint, box_of, f};
use crate::message::escape;

/// The drawing of one chart, for the file.
#[derive(Clone, PartialEq)]
pub struct ChartDrawing {
    ops: Vec<DrawOp>,
    /// The size the calls fill.
    size: Size,
    /// The weight of each face the calls name.
    weights: Vec<Weight>,
}

/// The texts of a chart stay out of every log (`ZK-006`).
impl std::fmt::Debug for ChartDrawing {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("ChartDrawing")
            .field("ops", &self.ops.len())
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl From<ChartPage> for ChartDrawing {
    fn from(page: ChartPage) -> Self {
        Self {
            size: Size::new(
                f64::from(page.size.width.get()),
                f64::from(page.size.height.get()),
            ),
            weights: page
                .document
                .faces
                .iter()
                .map(|face| face.weight())
                .collect(),
            ops: page.document.pages.into_iter().flatten().collect(),
        }
    }
}

/// The shapes of `drawing` over the box of `el`, under the words a screen
/// reader hears. `prefix` starts the name of each clip, one per element.
pub(super) fn chart_shapes(el: &ExportElement, drawing: &ChartDrawing, prefix: &str) -> String {
    let mut out = String::new();
    let words = el.chart.as_ref().map(|held| held.description.as_str());
    if let Some(words) = words.filter(|words| !words.is_empty()) {
        out.push_str("<title>");
        escape(&mut out, words);
        out.push_str("</title>");
    }
    let (at, size) = (el.rect, drawing.size);
    let fit = Affine::translate(at.origin().to_vec2())
        * Affine::scale_non_uniform(at.width() / size.width, at.height() / size.height);
    let mut placed = vec![fit];
    let mut clips = 0_usize;
    for op in &drawing.ops {
        let to = placed.last().copied().unwrap_or(fit);
        match op {
            DrawOp::FillRect { rect, color } => {
                out.push_str(&box_of(to.transform_rect_bbox(*rect), &filled(*color)));
            }
            DrawOp::StrokeRect { rect, color, width } => {
                let ink = stroked(*color, width.get() * scale_of(to));
                out.push_str(&box_of(to.transform_rect_bbox(*rect), &ink));
            }
            DrawOp::StrokeLine { line, color, width } => {
                let (from, end) = (to * line.p0, to * line.p1);
                let _ = write!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"{}/>",
                    f(from.x),
                    f(from.y),
                    f(end.x),
                    f(end.y),
                    stroked(*color, width.get() * scale_of(to))
                );
            }
            DrawOp::FillPath { path, color } => {
                path_shape(&mut out, &(to * path), &filled(*color));
            }
            DrawOp::StrokePath {
                path,
                color,
                stroke,
            } => {
                let ink = stroked(*color, stroke.width * scale_of(to));
                path_shape(&mut out, &(to * path), &ink);
            }
            DrawOp::Glyphs {
                face,
                size,
                glyphs,
                text,
                color,
                transform,
            } => {
                let run = Run {
                    glyphs,
                    text,
                    size: *size,
                    weight: drawing.weights.get(face.to_usize()).copied(),
                    ink: *color,
                };
                run.write(&mut out, to * *transform);
            }
            DrawOp::PushClip(rect) => {
                clips += 1;
                let _ = write!(out, "<clipPath id=\"{prefix}-{clips}\">");
                out.push_str(&box_of(to.transform_rect_bbox(*rect), ""));
                let _ = write!(out, "</clipPath><g clip-path=\"url(#{prefix}-{clips})\">");
            }
            DrawOp::PopClip => out.push_str("</g>"),
            DrawOp::PushTransform(inner) => placed.push(to * *inner),
            DrawOp::PopTransform => {
                placed.pop();
            }
            // No chart draws a picture.
            DrawOp::Image { .. } | DrawOp::EncodedImage { .. } => {}
        }
    }
    out
}

/// One run of letters on a line.
struct Run<'a> {
    glyphs: &'a [PrintGlyph],
    text: &'a str,
    size: Px<Surface>,
    weight: Option<Weight>,
    ink: Rgba,
}

impl Run<'_> {
    /// Write the run as a text a reader selects, `to` placing its origin. The
    /// length the painter gave it holds in a reader that lacks the face.
    fn write(&self, out: &mut String, to: Affine) {
        let Some(line) = self.glyphs.first() else {
            return;
        };
        if self.text.trim().is_empty() {
            return;
        }
        // The place of a glyph is an offset from the pen, which its advance moves.
        let width: f64 = self.glyphs.iter().map(|glyph| glyph.advance.get()).sum();
        let at = to * Point::new(line.x.get(), line.y.get());
        let scale = scale_of(to);
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" font-family=\"Noto Sans, sans-serif\"",
            f(at.x),
            f(at.y),
            f(self.size.get() * scale)
        );
        if self.weight.is_some_and(|weight| weight.as_bool()) {
            out.push_str(" font-weight=\"bold\"");
        }
        let _ = write!(
            out,
            " textLength=\"{}\" lengthAdjust=\"spacingAndGlyphs\"{}",
            f(width * scale),
            filled(self.ink)
        );
        let [a, b, ..] = to.as_coeffs();
        let turn = b.atan2(a).to_degrees();
        if f(turn) != "0" {
            let _ = write!(
                out,
                " transform=\"rotate({} {} {})\"",
                f(turn),
                f(at.x),
                f(at.y)
            );
        }
        out.push('>');
        escape(out, self.text);
        out.push_str("</text>");
    }
}

/// How much `to` grows a length.
fn scale_of(to: Affine) -> f64 {
    to.determinant().abs().sqrt()
}

fn filled(colour: Rgba) -> String {
    SvgPaint {
        attribute: PaintAttribute::Fill,
        colour,
    }
    .to_string()
}

fn stroked(colour: Rgba, width: f64) -> String {
    let paint = SvgPaint {
        attribute: PaintAttribute::Stroke,
        colour,
    };
    format!(
        " fill=\"none\"{paint} stroke-width=\"{}\" stroke-linejoin=\"round\"",
        f(width)
    )
}

fn path_shape(out: &mut String, path: &BezPath, ink: &str) {
    out.push_str("<path d=\"");
    for step in path.iter() {
        let (letter, points): (char, &[Point]) = match &step {
            PathEl::MoveTo(end) => ('M', &[*end]),
            PathEl::LineTo(end) => ('L', &[*end]),
            PathEl::QuadTo(control, end) => ('Q', &[*control, *end]),
            PathEl::CurveTo(first, second, end) => ('C', &[*first, *second, *end]),
            PathEl::ClosePath => ('Z', &[]),
        };
        out.push(letter);
        for (rank, point) in points.iter().enumerate() {
            let apart = if rank == 0 { "" } else { " " };
            let _ = write!(out, "{apart}{} {}", f(point.x), f(point.y));
        }
    }
    let _ = write!(out, "\"{ink}/>");
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "svg_chart_tests.rs"]
mod tests;
