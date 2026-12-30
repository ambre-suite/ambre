//! The deck as a PowerPoint file (`toile-pptx-export`): the board side of the
//! map onto the model of `ambre-pptx`.
//!
//! The board walk hands one [`PptxSlideSource`] per slide, in play order. This
//! module fits each frame onto the slide, and maps every element onto the
//! nearest item PowerPoint holds. The report names each construct it
//! approximates or drops (`INTEROP-003`). The writer of `ambre-pptx` then
//! carries every item, so this report is the whole report.
//!
//! | On the board | In the file | Outcome |
//! | :--- | :--- | :--- |
//! | a shape, a vector path, a text | the same shape, text left editable | carried |
//! | the label of a shape | the text of the shape, wrapped | carried |
//! | the runs of a text, its alignment, its place in height, its lists | the same | carried |
//! | a picture with its pixels | an embedded PNG | carried |
//! | a chart | a chart of its values, which PowerPoint edits | carried |
//! | the ground and the outline of a chart | nothing | dropped |
//! | a straight connector | a connection shape bound to its two shapes | carried |
//! | the fill of a frame | the background of its slide | carried |
//! | a speaker note | the notes page of its slide | carried |
//! | a sticky note | a rounded rectangle holding its text | approximated |
//! | a freehand stroke | a freeform line of one width | approximated |
//! | an elbow or a curved connector | the connector PowerPoint routes itself | approximated |
//! | a connector caption | a text box at the middle of the line | approximated |
//! | a group | its members, ungrouped | approximated |
//! | an embed, a document embed, a frame off the deck | nothing | dropped |
//! | a picture without its pixels | nothing | dropped |

use ambre_bus::interop::{Direction, FileFormat, Outcome};
use ambre_core::id::{Element, Id};
use ambre_core::index::Pos;
use ambre_core::{Board, Body, FontFamily, PrintLength, Pt, Px, Rgba};
use ambre_pptx::model::{
    Attachment, Cap as PptxCap, Connector, ConnectorEnd, Deck, DeckChart, Geometry, Item, Line,
    PathSegment, Picture, Placement, Route, Shape, Site, Slide, SlideItems, SlidePoint, SlideSize,
    TextBody,
};
use kurbo::{BezPath, PathEl, Point, Rect, Shape as _};

use super::ExportElement;
use crate::logic::document::values::{
    Anchor, ElementKind, ElementStyle, EndCaps, FlowShape, PathType, ShapeKind,
};
use crate::message::{Cap, STICKY_DEFAULT_FILL, ToileConstruct, ToileReport};
use crate::ui::label::{LABEL_H, LABEL_W};
use crate::ui::walk::{TEXT_PAD, TextHost, resolved_text_ink, sticky_or_style_font_size};

/// The width of every slide of the deck. PowerPoint opens a new deck on it.
const SLIDE_WIDTH: PrintLength<Pt> = SlideSize::WIDESCREEN.width;

/// The ink of a text whose style names none: the theme ink of a light board.
const DEFAULT_INK: Rgba = Rgba::from_bits(0x1F29_37FF);

/// The ground of a slide of the file.
const WHITE: Rgba = Rgba::from_bits(0xFFFF_FFFF);

/// One slide of the board walk: the region it frames and what lies in it.
#[derive(Clone, PartialEq)]
pub struct PptxSlideSource {
    /// The world rect the slide frames: the frame of the slide, or the
    /// content of the whole board for a deck with no slide.
    pub frame: Rect,
    /// The title of the frame, empty for an untitled one.
    pub name: String,
    /// The speaker notes of the frame.
    pub notes: String,
    /// The fill of the frame, or `None` for the white of a slide.
    pub ground: Option<Rgba>,
    /// Every element that meets the frame, in paint order, bottom first.
    pub elements: Vec<PptxElement>,
    /// Every connector whose line meets the frame.
    pub connectors: Vec<PptxConnector>,
}

/// The title and the notes print as their lengths alone (`ZK-006`).
impl std::fmt::Debug for PptxSlideSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PptxSlideSource")
            .field("frame", &self.frame)
            .field("name", &ambre_core::Redacted::new(self.name.as_str()))
            .field("notes", &ambre_core::Redacted::new(self.notes.as_str()))
            .field("ground", &self.ground)
            .field("elements", &self.elements)
            .field("connectors", &self.connectors)
            .finish()
    }
}

/// One element of a slide, with the id a connector names it by.
#[derive(Clone, PartialEq, Debug)]
pub struct PptxElement {
    pub id: Id<Element>,
    pub element: ExportElement,
    /// For a freehand stroke: the smoothed samples, in world units. Empty for
    /// every other kind.
    pub stroke: Vec<Point>,
}

/// One connector of a slide: its two ends, its route and its look.
#[derive(Clone, PartialEq)]
pub struct PptxConnector {
    pub from: Id<Element>,
    pub from_anchor: Anchor,
    /// The world point the line starts at.
    pub start: Point,
    pub to: Id<Element>,
    pub to_anchor: Anchor,
    /// The world point the line ends at.
    pub end: Point,
    pub path: PathType,
    pub caps: EndCaps,
    pub style: ElementStyle,
    /// The caption on the line, empty for none.
    pub caption: String,
}

/// The caption prints as its length alone (`ZK-006`).
impl std::fmt::Debug for PptxConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PptxConnector")
            .field("from", &self.from)
            .field("to", &self.to)
            .field("path", &self.path)
            .field("caption", &ambre_core::Redacted::new(self.caption.as_str()))
            .finish_non_exhaustive()
    }
}

/// The deck to write, and what the map could not carry whole.
#[derive(Clone, Debug, PartialEq)]
pub struct PptxExport {
    pub deck: Deck,
    pub report: ToileReport,
}

/// The deck of `slides`, in their order, and its report.
///
/// The first slide sets the slide size, at one point per world unit. The
/// import reads a slide the same way, so a deck read and written keeps its
/// geometry. A
/// frame past the edges a presentation accepts takes 960 pt wide, at its
/// ratio. Every frame then fits into that slide, centred.
#[must_use]
pub fn export_pptx(slides: &[PptxSlideSource]) -> PptxExport {
    let size = slides.first().map_or(SlideSize::WIDESCREEN, |first| {
        let own = SlideSize {
            width: PrintLength::<Pt>::narrowed(first.frame.width()),
            height: PrintLength::<Pt>::narrowed(first.frame.height()),
        };
        let edges = SlideSize::MIN_EDGE..=SlideSize::MAX_EDGE;
        if edges.contains(&own.width) && edges.contains(&own.height) {
            own
        } else {
            SlideSize::with_aspect_of(SLIDE_WIDTH, own)
        }
    });
    let mut report = ToileReport::new(Direction::Export, FileFormat::Pptx);
    let slides = slides
        .iter()
        .map(|source| map_slide(source, size, &mut report))
        .collect();
    PptxExport {
        deck: Deck { size, slides },
        report,
    }
}

/// How a frame lands on a slide: one uniform scale, and the offset that
/// centres it.
#[derive(Clone, Copy)]
struct Fit {
    /// The world corner of the frame.
    origin: Point,
    /// Points per world unit.
    scale: f64,
    /// Where the corner of the frame lands on the slide, in points.
    offset: kurbo::Vec2,
}

impl Fit {
    fn new(frame: Rect, size: SlideSize) -> Self {
        let (w, h) = (f64::from(size.width.get()), f64::from(size.height.get()));
        let scale = (w / frame.width()).min(h / frame.height());
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        Self {
            origin: frame.origin(),
            scale,
            offset: kurbo::Vec2::new(
                (w - frame.width() * scale) / 2.0,
                (h - frame.height() * scale) / 2.0,
            ),
        }
    }

    fn point(&self, p: Point) -> SlidePoint {
        let at = (p - self.origin) * self.scale + self.offset;
        SlidePoint {
            x: PrintLength::<Pt>::narrowed(at.x),
            y: PrintLength::<Pt>::narrowed(at.y),
        }
    }

    fn length(&self, world: Px<Board>) -> PrintLength<Pt> {
        PrintLength::<Pt>::narrowed(world.get() * self.scale)
    }

    fn placement(&self, rect: Rect, rotation: ambre_core::Radians) -> Placement {
        Placement {
            origin: self.point(rect.origin()),
            width: self.length(Px::<Board>::new(rect.width())),
            height: self.length(Px::<Board>::new(rect.height())),
            rotation,
        }
    }
}

/// One slide: its elements, then its connectors, then their captions.
fn map_slide(source: &PptxSlideSource, size: SlideSize, report: &mut ToileReport) -> Slide {
    let fit = Fit::new(source.frame, size);
    let mut items = Vec::new();
    // Where each element landed among the items, for the connectors that
    // name it.
    let mut placed: Vec<(&Id<Element>, Pos<SlideItems>)> = Vec::new();
    let ground = source.ground.unwrap_or(WHITE);
    for el in &source.elements {
        let is_chart = el.element.kind == ElementKind::Chart;
        if is_chart && holds_own_ground(&el.element.style, ground) {
            report.record(ToileConstruct::ChartGround, Outcome::Dropped);
        }
        if let Some(item) = map_element(el, &fit, report) {
            placed.push((&el.id, Pos::<SlideItems>::from_usize(items.len())));
            items.push(item);
        }
    }
    let mut captions = Vec::new();
    for connector in &source.connectors {
        let attach = |id: &Id<Element>, anchor: Anchor| {
            let item = placed.iter().find(|(e, _)| *e == id).map(|(_, at)| *at)?;
            Some(Attachment {
                item,
                site: site_of(anchor)?,
            })
        };
        let route = match connector.path {
            PathType::Straight => Route::Straight,
            PathType::Elbow => Route::Elbow,
            PathType::Curved => Route::Curved,
        };
        let outcome = match route {
            Route::Straight => Outcome::Carried,
            Route::Elbow | Route::Curved => Outcome::Approximated,
        };
        report.record(ToileConstruct::Connector, outcome);
        let style = &connector.style;
        items.push(Item::Connector(Connector {
            name: "Connector".to_owned(),
            route,
            start: ConnectorEnd {
                at: fit.point(connector.start),
                attached: attach(&connector.from, connector.from_anchor),
            },
            end: ConnectorEnd {
                at: fit.point(connector.end),
                attached: attach(&connector.to, connector.to_anchor),
            },
            line: Line {
                colour: faded(style.stroke.unwrap_or(DEFAULT_INK), style),
                width: fit.length(Px::<Board>::new(style.stroke_w.widened().get().max(1.0))),
            },
            start_cap: cap(connector.caps.start),
            end_cap: cap(connector.caps.end),
        }));
        if !connector.caption.trim().is_empty() {
            report.record(ToileConstruct::ConnectorLabel, Outcome::Approximated);
            captions.push(caption_box(connector, &fit));
        }
    }
    items.extend(captions);
    if !source.notes.trim().is_empty() {
        report.record(ToileConstruct::SpeakerNotes, Outcome::Carried);
    }
    Slide {
        name: source.name.clone(),
        items,
        notes: source.notes.clone(),
        background: source.ground,
    }
}

/// Whether a chart of `style` shows a paint the file has no place for. A chart
/// of a file shows its slide, whose colour is `ground`.
fn holds_own_ground(style: &ElementStyle, ground: Rgba) -> bool {
    style.stroke.is_some() || style.fill.is_some_and(|fill| fill != ground)
}

/// The site of a box where a connector holds on, for an anchor that names
/// one. The centre and a free point hold on nowhere PowerPoint knows, so
/// the end stays where it lies.
const fn site_of(anchor: Anchor) -> Option<Site> {
    match anchor {
        Anchor::Top => Some(Site::Top),
        Anchor::Left => Some(Site::Left),
        Anchor::Bottom => Some(Site::Bottom),
        Anchor::Right => Some(Site::Right),
        Anchor::Center | Anchor::Free { .. } => None,
    }
}

const fn cap(cap: Cap) -> PptxCap {
    match cap {
        Cap::Plain => PptxCap::Plain,
        Cap::Arrow => PptxCap::Arrow,
    }
}

/// The caption of a connector, as a text box centred on the middle of its
/// line.
fn caption_box(connector: &PptxConnector, fit: &Fit) -> Item {
    let middle = connector.start.midpoint(connector.end);
    let rect = Rect::from_center_size(middle, (LABEL_W.get(), LABEL_H.get()));
    Item::Shape(Shape {
        name: "Connector label".to_owned(),
        at: fit.placement(rect, ambre_core::Radians::ZERO),
        geometry: Geometry::Rect,
        fill: None,
        line: None,
        text: Some(text_body(
            connector.caption.clone().into(),
            &connector.style,
            fit,
            TextHost::Shape,
            PrintLength::<Pt>::ZERO,
        )),
    })
}

/// The item of one element, or `None` for a kind the file cannot hold. The
/// report names each one either way but the plain carried shape.
fn map_element(el: &PptxElement, fit: &Fit, report: &mut ToileReport) -> Option<Item> {
    let e = &el.element;
    let at = fit.placement(e.rect, e.rotation);
    let style = &e.style;
    let outline = || {
        style.stroke.map(|colour| Line {
            colour: faded(colour, style),
            width: fit.length(style.stroke_w.widened()),
        })
    };
    let fill = || style.fill.map(|colour| faded(colour, style));
    let shape = |name: &str, geometry: Geometry| Shape {
        name: name.to_owned(),
        at,
        geometry,
        fill: fill(),
        line: outline(),
        text: None,
    };
    // A shape with an area holds its label as its own text (`TOILE-IO-202`).
    let labelled = |name: &str, geometry: Geometry| Shape {
        text: label_body(e, fit),
        ..shape(name, geometry)
    };
    let item = match e.kind {
        ElementKind::Shape(ShapeKind::Rect) => {
            let corner = style.corner.widened();
            let geometry = if corner.get() > 0.0 {
                Geometry::RoundRect {
                    radius: fit.length(corner),
                }
            } else {
                Geometry::Rect
            };
            Item::Shape(labelled("Rectangle", geometry))
        }
        ElementKind::Shape(ShapeKind::Ellipse) => {
            Item::Shape(labelled("Ellipse", Geometry::Ellipse))
        }
        ElementKind::Shape(ShapeKind::Triangle) => {
            Item::Shape(labelled("Triangle", Geometry::Triangle))
        }
        // The preset of each, set to the slant and the lid the board draws.
        ElementKind::Shape(ShapeKind::Flow(shape)) => {
            let lean = fit.length(FlowShape::lean(e.rect));
            let lid = fit.length(FlowShape::half_lid(e.rect));
            let (name, geometry) = match shape {
                FlowShape::Diamond => ("Diamond", Geometry::Diamond),
                FlowShape::Parallelogram => ("Parallelogram", Geometry::Parallelogram { lean }),
                FlowShape::Cylinder => ("Cylinder", Geometry::Cylinder { lid }),
                FlowShape::Hexagon => ("Hexagon", Geometry::Hexagon { lean }),
            };
            Item::Shape(labelled(name, geometry))
        }
        // A line has no inside to fill.
        ElementKind::Shape(ShapeKind::Line) => Item::Shape(Shape {
            fill: None,
            ..shape("Line", Geometry::Line)
        }),
        ElementKind::Shape(ShapeKind::Path) => {
            let path = e.path.as_ref()?;
            Item::Shape(Shape {
                at: fit.placement(path.bounding_box(), e.rotation),
                ..shape("Path", Geometry::Freeform(segments(path, fit)))
            })
        }
        ElementKind::Text => Item::Shape(Shape {
            name: "Text".to_owned(),
            at,
            geometry: Geometry::Rect,
            fill: None,
            line: None,
            text: Some(text_body(
                e.text.clone().unwrap_or_default(),
                style,
                fit,
                TextHost::Text,
                PrintLength::<Pt>::ZERO,
            )),
        }),
        ElementKind::Sticky => {
            report.record(ToileConstruct::StickyNote, Outcome::Approximated);
            Item::Shape(Shape {
                name: "Sticky note".to_owned(),
                at,
                geometry: Geometry::RoundRect {
                    radius: fit.length(style.corner.widened()),
                },
                fill: Some(faded(style.fill.unwrap_or(STICKY_DEFAULT_FILL), style)),
                line: None,
                text: Some(text_body(
                    e.text.clone().unwrap_or_default(),
                    style,
                    fit,
                    TextHost::Sticky,
                    fit.length(TextHost::Sticky.inset()),
                )),
            })
        }
        ElementKind::Drawing => {
            let mut path = BezPath::new();
            let mut points = el.stroke.iter().copied();
            let first = points.next()?;
            path.move_to(first);
            points.for_each(|p| path.line_to(p));
            report.record(ToileConstruct::FreehandStroke, Outcome::Approximated);
            Item::Shape(Shape {
                name: "Freehand stroke".to_owned(),
                at: fit.placement(path.bounding_box(), e.rotation),
                geometry: Geometry::Freeform(segments(&path, fit)),
                fill: None,
                line: Some(Line {
                    colour: faded(style.stroke.unwrap_or(DEFAULT_INK), style),
                    width: fit.length(Px::<Board>::new(style.stroke_w.widened().get().max(1.0))),
                }),
                text: None,
            })
        }
        ElementKind::Image => {
            let Some(png) = &e.image_png else {
                report.record(ToileConstruct::Picture, Outcome::Dropped);
                return None;
            };
            Item::Picture(Picture {
                name: "Picture".to_owned(),
                at,
                format: ambre_pptx::model::PictureFormat::Png,
                bytes: png.clone().into_role(),
            })
        }
        ElementKind::Group => {
            // The members land one by one, ungrouped.
            report.record(ToileConstruct::Group, Outcome::Approximated);
            return None;
        }
        ElementKind::Chart => {
            let held = e.chart.as_deref()?;
            Item::Chart(Box::new(DeckChart {
                name: "Chart".to_owned(),
                at,
                description: held.description.clone(),
                chart: held.chart.clone(),
            }))
        }
        ElementKind::Frame | ElementKind::Embed | ElementKind::DocEmbed => {
            let construct = match e.kind {
                ElementKind::Frame => ToileConstruct::Frame,
                ElementKind::Embed => ToileConstruct::Embed,
                _ => ToileConstruct::EmbeddedDocument,
            };
            report.record(construct, Outcome::Dropped);
            return None;
        }
    };
    report.record(ToileConstruct::Element, Outcome::Carried);
    Some(item)
}

/// The steps of a path, in slide points.
fn segments(path: &BezPath, fit: &Fit) -> Vec<PathSegment> {
    path.elements()
        .iter()
        .map(|el| match *el {
            PathEl::MoveTo(p) => PathSegment::MoveTo(fit.point(p)),
            PathEl::LineTo(p) => PathSegment::LineTo(fit.point(p)),
            PathEl::QuadTo(c, p) => PathSegment::QuadTo {
                control: fit.point(c),
                end: fit.point(p),
            },
            PathEl::CurveTo(a, b, p) => PathSegment::CubicTo {
                first: fit.point(a),
                second: fit.point(b),
                end: fit.point(p),
            },
            PathEl::ClosePath => PathSegment::Close,
        })
        .collect()
}

/// The body `body` in the face, the size, the ink and the emphasis of
/// `style`, set and placed as an element of `host` draws it. Each run and
/// each paragraph keeps its look.
fn text_body(
    mut body: Body,
    style: &ElementStyle,
    fit: &Fit,
    host: TextHost,
    inset: PrintLength<Pt>,
) -> TextBody {
    let font = &style.font;
    let (align, place) = host.seat();
    body.map_runs(|look| {
        look.size = look.size.and_then(|size| {
            let size = fit.length(Px::<Board>::new(f64::from(size.to_px().get())));
            ambre_core::FontSize::new(size.get())
        });
        look.family = look
            .family
            .take()
            .map(|family| FontFamily::Other(typeface(Some(&family))));
    });
    TextBody {
        text: body,
        typeface: typeface(font.family.as_ref()),
        size: text_size(style, fit),
        colour: style.text_color.unwrap_or(DEFAULT_INK),
        weight: ambre_core::Flag::from_bool(font.weight.is_bold()),
        slant: font.italic,
        underline: font.underline,
        strikethrough: font.strikethrough,
        anchor: style.place.unwrap_or(place),
        align: style.align.unwrap_or(align),
        inset,
    }
}

/// The label of a shape as the board draws it (`TOILE-310`), wrapped at the
/// width of its box, inside the padding of the board. Its size and its ink
/// are the ones the board resolves (`TOILE-311`, `TOILE-312`). So a label of
/// automatic size and ink leaves at 14 points, in the ink of its fill. An
/// empty label leaves no text.
fn label_body(e: &ExportElement, fit: &Fit) -> Option<TextBody> {
    let body = e.text.as_ref().filter(|body| !body.text().is_empty())?;
    let style = &e.style;
    let size = sticky_or_style_font_size(TextHost::Shape, style, e.rect);
    let ink = resolved_text_ink(TextHost::Shape, style.text_color, style.fill);
    Some(TextBody {
        size: fit.length(Px::<Board>::new(f64::from(size.get()))),
        colour: ink.unwrap_or(DEFAULT_INK),
        ..text_body(
            body.clone(),
            style,
            fit,
            TextHost::Shape,
            fit.length(TEXT_PAD),
        )
    })
}

/// The face PowerPoint draws a family in. The bundled faces of the board
/// are rare on a desktop, so each takes the common face of its kind. The
/// sans takes the face of the theme.
fn typeface(family: Option<&FontFamily>) -> String {
    match family {
        None | Some(FontFamily::Sans) => String::new(),
        Some(FontFamily::Serif) => "Times New Roman".to_owned(),
        Some(FontFamily::Mono) => "Courier New".to_owned(),
        Some(FontFamily::Other(name)) => name.clone(),
    }
}

/// The size a text is drawn at, on the slide. An automatic size is the
/// default the board draws a text at.
fn text_size(style: &ElementStyle, fit: &Fit) -> PrintLength<Pt> {
    fit.length(Px::<Board>::new(f64::from(
        style.font.size.or_default().to_px().get(),
    )))
}

/// `colour` under the opacity of `style`.
fn faded(colour: Rgba, style: &ElementStyle) -> Rgba {
    let [r, g, b, a] = colour.channels();
    let opacity = style.opacity.get().clamp(0.0, 1.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the product lies in 0 ..= 255"
    )]
    let alpha = (f32::from(a) * opacity).round() as u8;
    Rgba::from_channels(r, g, b, alpha)
}

/// The count of occurrences a report entry reads, for the tests.
#[cfg(test)]
fn count(report: &ToileReport, construct: ToileConstruct, outcome: Outcome) -> u32 {
    report.count(construct, outcome).get()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "pptx_export_tests.rs"]
mod tests;
