//! SVG export (`toile-import-export`).
//!
//! Serializes a slice of [`ExportElement`] back to a resolution-independent SVG
//! document -- the inverse of [`super::svg_import`]. Output is **deterministic**
//! ("export is deterministic"): fixed attribute order and a single float
//! formatter, so the same board yields byte-identical SVG. Shapes map to SVG
//! primitives and `Shape(Path)` to `<path d=...>`, reusing `BezPath::to_svg`, the
//! same encoding the CRDT payload stores. Text maps to `<text>` with the size
//! and the paint it was drawn with (`TOILE-IO-088`). A picture maps to an
//! `<image>` carrying its pixels inline, so a reader outside Ambre resolves it
//! (`TOILE-IO-087`). A run set apart is a `<tspan>` of its look (`TOILE-IO-217`).
//!
//! A chart maps to a group of the shapes the screen draws (`svg_chart`).
//!
//! A kind the serializer cannot express writes nothing and is named in the
//! report the export returns (`TOILE-IO-025`). Dropping one in silence is a
//! file that reads as a board the user does not have.

use std::fmt::Write as _;

use ambre_core::Rgba;
use base64::Engine as _;
use kurbo::Rect;

use super::ExportElement;
use super::svg_chart::chart_shapes;
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::message::{
    Body, ElementStyle, InkProperty, RunLook, ToileConstruct, ToileReport, escape, run_css,
};
use ambre_bus::interop::{Direction, FileFormat, Outcome};

/// One SVG export: the document, and what it could not express
/// (`TOILE-IO-025`).
#[derive(Clone, PartialEq, Eq)]
pub struct SvgExport {
    pub document: String,
    /// Each kind the serializer has no shape for, with its count, in the
    /// order the board first holds it.
    pub report: ToileReport,
}

/// The document prints as its length alone (`ZK-006`). The report names
/// element kinds, never their content, so it prints whole.
impl std::fmt::Debug for SvgExport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SvgExport")
            .field("document", &crate::logic::ByteLen::new(&self.document))
            .field("report", &self.report)
            .finish()
    }
}

/// Serialize `elements` to a standalone SVG document. The `viewBox` spans the
/// union of every element's bounds (a 1-unit box for an empty input).
pub fn export_svg(elements: &[ExportElement]) -> SvgExport {
    let bounds = union_bounds(elements).unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0));
    // The frame runs from the origin, or from the content's own corner when the
    // board reaches left of or above it. No element then falls outside the
    // frame a reader crops to (`TOILE-IO-086`). A board in the positive
    // quadrant still writes `0 0 W H`. A reader that would normalize a non-zero
    // origin away has nothing to normalize, so a re-import lands where it
    // left.
    let x0 = bounds.x0.min(0.0);
    let y0 = bounds.y0.min(0.0);
    let w = (bounds.x1 - x0).max(1.0);
    let h = (bounds.y1 - y0).max(1.0);
    let mut out = String::new();
    // Header: fixed attribute order for byte-stability.
    let _ = write!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\">",
        f(x0),
        f(y0),
        f(w),
        f(h)
    );
    out.push('\n');
    let mut report = ToileReport::new(Direction::Export, FileFormat::Svg);
    for (rank, el) in elements.iter().enumerate() {
        match element_svg(el, rank) {
            Some(frag) => {
                out.push_str("  ");
                out.push_str(&frag);
                out.push('\n');
                if let Some(outcome) = text_outcome(el) {
                    report.record(outcome.0, outcome.1);
                }
            }
            None => report.record(kind_construct(el.kind), Outcome::Dropped),
        }
    }
    out.push_str("</svg>\n");
    SvgExport {
        document: out,
        report,
    }
}

/// What a skipped element is called in the report. A user reads this, so it
/// names the thing on the board rather than the variant.
const fn kind_construct(kind: ElementKind) -> ToileConstruct {
    match kind {
        ElementKind::Sticky => ToileConstruct::StickyNote,
        ElementKind::Group => ToileConstruct::Group,
        ElementKind::Frame => ToileConstruct::Frame,
        ElementKind::Embed => ToileConstruct::Embed,
        ElementKind::Chart => ToileConstruct::Chart,
        ElementKind::DocEmbed => ToileConstruct::EmbeddedDocument,
        ElementKind::Drawing => ToileConstruct::FreehandStroke,
        ElementKind::Image => ToileConstruct::Picture,
        _ => ToileConstruct::Element,
    }
}

/// One element's SVG fragment, or `None` for a kind no SVG shape expresses.
/// The caller reports what it skipped (`TOILE-IO-025`).
///
/// A rotated element carries a `transform` about its own centre
/// (`TOILE-IO-026`); the board stores the box unrotated, as the render pass
/// reads it.
fn element_svg(el: &ExportElement, rank: usize) -> Option<String> {
    if let Some(drawing) = &el.drawing {
        // One group, so a program that opens the file moves it whole.
        let turn = rotation_attr(el).map_or_else(String::new, |tf| format!(" {tf}"));
        let mut shapes = chart_shapes(el, drawing, &format!("chart-{rank}"));
        if el.style.stroke.is_some() {
            let outline = ElementStyle {
                fill: None,
                ..el.style.clone()
            };
            shapes.push_str(&box_of(el.rect, &paint_attrs(&outline)));
        }
        return Some(format!("<g{turn}>{shapes}</g>"));
    }
    let body = element_shape(el)?;
    Some(match rotation_attr(el) {
        Some(tf) => format!("<g {tf}>{body}</g>"),
        None => body,
    })
}

/// The `transform` that carries an element's rotation, or `None` when it is
/// axis-aligned. Degrees about the rect centre, which is the angle the board
/// stores (`TOILE-IO-026`).
fn rotation_attr(el: &ExportElement) -> Option<String> {
    if !el.rotation.is_finite() || el.rotation == ambre_core::Radians::ZERO {
        return None;
    }
    let c = el.rect.center();
    Some(format!(
        "transform=\"rotate({} {} {})\"",
        f(el.rotation.to_degrees()),
        f(c.x),
        f(c.y)
    ))
}

/// The shape alone, without the rotation wrapper.
fn element_shape(el: &ExportElement) -> Option<String> {
    let r = el.rect;
    match el.kind {
        ElementKind::Shape(ShapeKind::Rect) => Some(box_of(r, &paint_attrs(&el.style))),
        ElementKind::Shape(ShapeKind::Ellipse) => Some(format!(
            "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"{}/>",
            f(r.center().x),
            f(r.center().y),
            f(r.width() / 2.0),
            f(r.height() / 2.0),
            paint_attrs(&el.style)
        )),
        ElementKind::Shape(ShapeKind::Line) => Some(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"{}/>",
            f(r.x0),
            f(r.y0),
            f(r.x1),
            f(r.y1),
            paint_attrs(&el.style)
        )),
        ElementKind::Shape(ShapeKind::Triangle) => {
            // Isoceles triangle inscribed in the AABB (apex top-center).
            let pts = format!(
                "{},{} {},{} {},{}",
                f(r.center().x),
                f(r.y0),
                f(r.x1),
                f(r.y1),
                f(r.x0),
                f(r.y1)
            );
            Some(format!(
                "<polygon points=\"{pts}\"{}/>",
                paint_attrs(&el.style)
            ))
        }
        ElementKind::Shape(ShapeKind::Flow(shape)) => Some(format!(
            "<path d=\"{}\"{}/>",
            shape.drawing(r).to_svg(),
            paint_attrs(&el.style)
        )),
        ElementKind::Shape(ShapeKind::Path) => {
            let d = el.path.as_ref()?.to_svg();
            Some(format!("<path d=\"{d}\"{}/>", paint_attrs(&el.style)))
        }
        ElementKind::Text => {
            // The size and the ink the board drew it with, so the text comes
            // back as it left rather than in the reader's default
            // (`TOILE-IO-088`). A size the style leaves automatic is the
            // default the board draws a free text at.
            let size = f64::from(el.style.font.size.or_default().to_px().get());
            let paint = SvgPaint {
                attribute: PaintAttribute::Fill,
                colour: el.style.text_color.unwrap_or(Rgba::from_bits(0x0000_00FF)),
            };
            let mut out = format!(
                "<text x=\"{}\" y=\"{}\" font-size=\"{}\"{paint}",
                f(r.x0),
                f(r.y1),
                f(size)
            );
            let mut own = RunLook {
                family: el.style.font.family.clone(),
                ..el.style.font.switches()
            };
            // A switch a text leaves off is the default of every reader.
            own.drop_same(&ElementStyle::default().font.switches());
            end_tag(&own, &mut out);
            let lines = el.text.as_ref().map(Body::lines).unwrap_or_default();
            for (i, line) in lines.into_iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                for (letters, look) in line.pieces {
                    if !look.is_plain() {
                        out.push_str("<tspan");
                        end_tag(look, &mut out);
                    }
                    escape(&mut out, letters);
                    if !look.is_plain() {
                        out.push_str("</tspan>");
                    }
                }
            }
            out.push_str("</text>");
            Some(out)
        }
        ElementKind::Image => {
            // The pixels ride inline. A content address is Ambre's own name for
            // a blob, and no reader outside it resolves one (`TOILE-IO-087`).
            // What the board holds in plaintext is the thumbnail, so that is
            // the resolution an exported page gets (`TOILE-IO-100`).
            let png = el.image_png.as_ref()?;
            let data = base64::engine::general_purpose::STANDARD.encode(png.as_bytes());
            Some(format!(
                "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"data:image/png;base64,{data}\"/>",
                f(r.x0),
                f(r.y0),
                f(r.width()),
                f(r.height())
            ))
        }
        // A sticky, a group, a frame, an embed and a freehand stroke have no
        // SVG shape here. The caller names each one in the report.
        _ => None,
    }
}

/// A rectangle over `at`, in the paint `ink`.
pub(super) fn box_of(at: Rect, ink: &str) -> String {
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{ink}/>",
        f(at.x0),
        f(at.y0),
        f(at.width()),
        f(at.height())
    )
}

/// What the file loses of the text of an element it writes. The label of a
/// shape has no counterpart here. A text keeps the look of its runs, on lines
/// that run from its left edge with no marker.
fn text_outcome(el: &ExportElement) -> Option<(ToileConstruct, Outcome)> {
    let body = el.text.as_ref().filter(|body| !body.text().is_empty())?;
    if el.kind != ElementKind::Text {
        return Some((ToileConstruct::Text, Outcome::Dropped));
    }
    let set = !body.has_no_paragraph_look() || el.style.align.is_some() || el.style.place.is_some();
    set.then_some((ToileConstruct::TextFormatting, Outcome::Approximated))
}

/// Write the style of `look`, and end the tag it stands in.
fn end_tag(look: &RunLook, out: &mut String) {
    let css = run_css(look, InkProperty::Fill);
    if !css.is_empty() {
        out.push_str(" style=\"");
        escape(out, &css);
        out.push('"');
    }
    out.push('>');
}

/// The `fill`/`stroke`/`stroke-width` attribute string for a styled shape, in a
/// fixed order for byte-stability. Colors come from the RGBA `ElementStyle`.
fn paint_attrs(style: &ElementStyle) -> String {
    let mut s = String::new();
    match style.fill {
        Some(colour) => {
            let paint = SvgPaint {
                attribute: PaintAttribute::Fill,
                colour,
            };
            let _ = write!(s, "{paint}");
        }
        None => s.push_str(" fill=\"none\""),
    }
    if let Some(colour) = style.stroke {
        let paint = SvgPaint {
            attribute: PaintAttribute::Stroke,
            colour,
        };
        let _ = write!(s, "{paint}");
        let _ = write!(
            s,
            " stroke-width=\"{}\"",
            f(f64::from(style.stroke_w.get()))
        );
    }
    s
}

/// The SVG attribute a colour paints.
#[derive(Clone, Copy)]
pub(super) enum PaintAttribute {
    Fill,
    Stroke,
}

/// One colour as SVG attributes: the `#rrggbb` paint, then its opacity when
/// the colour is translucent. SVG 1.1 readers take no alpha in the paint.
pub(super) struct SvgPaint {
    pub(super) attribute: PaintAttribute,
    pub(super) colour: Rgba,
}

impl std::fmt::Display for SvgPaint {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (paint, opacity) = match self.attribute {
            PaintAttribute::Fill => ("fill", "fill-opacity"),
            PaintAttribute::Stroke => ("stroke", "stroke-opacity"),
        };
        write!(out, " {paint}=\"{}\"", self.colour.rgb())?;
        let [.., alpha] = self.colour.channels();
        if alpha < u8::MAX {
            // The ratio is taken in `f32`, so the digits stay those an export
            // has always written.
            write!(
                out,
                " {opacity}=\"{}\"",
                f(f64::from(f32::from(alpha) / 255.0))
            )?;
        }
        Ok(())
    }
}

/// Union AABB of every element's rect, or `None` if the slice is empty.
fn union_bounds(elements: &[ExportElement]) -> Option<Rect> {
    elements
        .iter()
        .map(|e| e.rect)
        .reduce(|acc, r| acc.union(r))
}

/// Deterministic float formatting: up to 3 decimals, trailing zeros and a bare
/// decimal point trimmed, negative zero normalized. Keeps SVG output byte-stable.
pub(super) fn f(v: f64) -> String {
    if v == 0.0 {
        return "0".to_owned();
    }
    let mut s = format!("{v:.3}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" { "0".to_owned() } else { s }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "svg_export_tests.rs"]
mod tests;
