//! The shapes of a page: their geometry, their fill and line, their frames,
//! pictures and connectors.

use ambre_core::{Count, PrintLength, Pt, Rgba, Validated};

use super::path::{Exactness, ReadPath, enhanced_path, svg_path};
use super::state::{Landed, OdpReader, Owner, PageContext};
use super::styles::{Layer, Named, Prop, Props};
use super::values::{colour, item_id, length, nearest_site, numbers, placed};
use crate::PptxError;
use crate::model::{
    Attachment, Cap, Connector, ConnectorEnd, DeckChart, Geometry, Item, Line, PathSegment,
    Picture, Route, Shape, Site, SlidePoint, TextBody,
};
use crate::opc::PartName;
use crate::read::bounds::MAX_PICTURE_BYTES;
use crate::read::chart::{Met, met};
use crate::read::frame::Frame;
use crate::read::state::SlideOut;
use crate::read::values::picture_format;
use crate::read::xml::{Element, Ns};
use crate::report::{DeckConstruct, DeckOutcome};
use ambre_chart_codec::odf;

/// What an embedded object is to a deck.
enum Object {
    Drawn(Box<ambre_chart::FileChart>),
    /// A construct the deck lacks, which its replacement picture stands for.
    Other(DeckConstruct),
}

impl OdpReader<'_, '_> {
    /// A shape: its outline, its paint and its text. `holder` holds the
    /// paragraphs: the shape itself, or the text box of a frame.
    pub(super) fn shape(
        &mut self,
        shape: &Element,
        holder: &Element,
        context: PageContext<'_>,
        out: &mut SlideOut,
    ) -> Result<(), PptxError> {
        let class = shape.attr_in(Ns::Presentation, "class");
        if class.is_some() && context.owner == Owner::Master {
            return Ok(());
        }
        // An empty placeholder is a prompt LibreOffice shows in its editor.
        if shape.attr_in(Ns::Presentation, "placeholder") == Some("true") {
            return Ok(());
        }
        let Some(frame) = placed(shape).or_else(|| {
            let class = class?;
            context.master?.elements().find_map(|e| {
                (e.attr_in(Ns::Presentation, "class") == Some(class))
                    .then(|| placed(e))
                    .flatten()
            })
        }) else {
            return Ok(());
        };
        let layers = Self::layers(shape, context.doc);
        let fill = self.fill(&layers, Props::Graphic).flatten();
        let line = self.line(&layers);
        let text = self.text(holder, shape, &layers, context.doc)?;
        if matches!(class, Some("title")) && out.title.is_none() {
            out.title = text.as_ref().and_then(TextBody::first_line);
        }
        if class.is_some() && text.is_none() && fill.is_none() && line.is_none() {
            return Ok(());
        }
        let geometry = self.geometry(shape, &frame);
        let at = out.push(Item::Shape(Shape {
            name: shape
                .attr_in(Ns::Draw, "name")
                .unwrap_or_default()
                .to_owned(),
            at: frame.placement(),
            geometry,
            fill,
            line,
            text,
        }));
        self.count(out)?;
        if context.owner == Owner::Own
            && let Some(id) = item_id(shape)
        {
            // A glue point of this format names its edge, so no table is kept.
            out.ids.push((id.to_owned(), at, &[]));
        }
        Ok(())
    }

    /// The outline of `shape` in the box it fills. An outline the model
    /// lacks lands as its box, and the report names it.
    fn geometry(&mut self, shape: &Element, frame: &Frame) -> Geometry {
        let approximated = |reader: &mut Self| {
            reader
                .report
                .record(DeckConstruct::PresetShape, DeckOutcome::Approximated);
            Geometry::Rect
        };
        match shape.name() {
            // A text frame is a box.
            "frame" => Geometry::Rect,
            "rect" => match shape.attr_in(Ns::Draw, "corner-radius").and_then(length) {
                Some(radius) if radius > PrintLength::<Pt>::ZERO => Geometry::RoundRect { radius },
                _ => Geometry::Rect,
            },
            "ellipse" | "circle" => match shape.attr_in(Ns::Draw, "kind") {
                None | Some("full") => Geometry::Ellipse,
                Some(_) => approximated(self),
            },
            "line" => frame.line(),
            "path" | "polygon" | "polyline" => match self.path(shape, frame) {
                Some(path) => Geometry::Freeform(path),
                None => Geometry::Rect,
            },
            "custom-shape" => self.custom(shape, frame),
            _ => approximated(self),
        }
    }

    /// The outline of a custom shape: a preset the model holds, or the path
    /// of its enhanced geometry when every step is a plain point.
    fn custom(&mut self, shape: &Element, frame: &Frame) -> Geometry {
        let enhanced = shape.child(Ns::Draw, "enhanced-geometry");
        let kind = enhanced
            .and_then(|g| g.attr_in(Ns::Draw, "type"))
            .unwrap_or("non-primitive");
        let kind = kind.strip_prefix("ooxml-").unwrap_or(kind);
        match kind {
            "rectangle" | "rect" => Geometry::Rect,
            "round-rectangle" | "roundRect" => {
                // The modifier of the rounded rectangle of LibreOffice is the
                // radius in 21 600ths of the shorter edge, 3 600 by default.
                let adjust = enhanced
                    .and_then(|g| g.attr_in(Ns::Draw, "modifiers"))
                    .and_then(|m| m.split_whitespace().next())
                    .and_then(|v| v.parse::<f32>().ok())
                    .filter(|v| v.is_finite())
                    .unwrap_or(3_600.0);
                let shorter = frame.width.min(frame.height);
                Geometry::RoundRect {
                    radius: PrintLength::<Pt>::new(shorter.get() * adjust / 21_600.0),
                }
            }
            "ellipse" => Geometry::Ellipse,
            "isosceles-triangle" | "triangle" => Geometry::Triangle,
            "line" | "straightConnector1" => frame.line(),
            _ => match enhanced.and_then(|g| enhanced_path(g, frame)) {
                Some(path) => Geometry::Freeform(path),
                None => {
                    self.report
                        .record(DeckConstruct::PresetShape, DeckOutcome::Approximated);
                    Geometry::Rect
                }
            },
        }
    }

    /// The path of a path, a polygon or a polyline, in slide coordinates.
    /// An arc lands as a line to its end, and the report names it.
    fn path(&mut self, shape: &Element, frame: &Frame) -> Option<Vec<PathSegment>> {
        let view: Vec<f32> = shape
            .attr_in(Ns::Svg, "viewBox")
            .map(numbers)
            .unwrap_or_default();
        let [min_x, min_y, view_w, view_h] = view.as_slice() else {
            return None;
        };
        let (min_x, min_y) = (*min_x, *min_y);
        let sx = if *view_w > 0.0 {
            frame.width.get() / view_w
        } else {
            1.0
        };
        let sy = if *view_h > 0.0 {
            frame.height.get() / view_h
        } else {
            1.0
        };
        let map = |x: f32, y: f32| SlidePoint {
            x: PrintLength::<Pt>::new(frame.x.get() + (x - min_x) * sx),
            y: PrintLength::<Pt>::new(frame.y.get() + (y - min_y) * sy),
        };
        if shape.name() == "path" {
            let ReadPath { steps, exactness } = svg_path(shape.attr_in(Ns::Svg, "d")?, map);
            if exactness == Exactness::Approximated {
                self.report
                    .record(DeckConstruct::PresetShape, DeckOutcome::Approximated);
            }
            return (!steps.is_empty()).then_some(steps);
        }
        let points = numbers(shape.attr_in(Ns::Draw, "points")?);
        let (pairs, _) = points.as_chunks::<2>();
        let mut steps: Vec<PathSegment> = pairs
            .iter()
            .enumerate()
            .map(|(i, [x, y])| {
                let at = map(*x, *y);
                if i == 0 {
                    PathSegment::MoveTo(at)
                } else {
                    PathSegment::LineTo(at)
                }
            })
            .collect();
        if shape.name() == "polygon" && !steps.is_empty() {
            steps.push(PathSegment::Close);
        }
        (!steps.is_empty()).then_some(steps)
    }

    /// The fill the first of `layers` sets in `group`: `Some(None)` for no
    /// fill, `None` when none sets one. A gradient or a hatch takes its
    /// first colour, a bitmap none, and the report names each.
    pub(super) fn fill(&mut self, layers: &[Layer<'_>], group: Props) -> Option<Option<Rgba>> {
        let get = |name: &'static str| self.index.first(layers, Prop::new(group, Ns::Draw, name));
        match get("fill")? {
            "none" => Some(None),
            "solid" => Some(get("fill-color").and_then(colour)),
            "gradient" => {
                let first = get("fill-gradient-name")
                    .and_then(|n| self.index.lookup(Named::Gradient, n))
                    .and_then(|g| g.attr_in(Ns::Draw, "start-color"))
                    .and_then(colour);
                self.report
                    .record(DeckConstruct::NonSolidFill, DeckOutcome::Approximated);
                Some(first)
            }
            "hatch" => {
                let first = get("fill-hatch-name")
                    .and_then(|n| self.index.lookup(Named::Hatch, n))
                    .and_then(|h| h.attr_in(Ns::Draw, "color"))
                    .and_then(colour);
                self.report
                    .record(DeckConstruct::NonSolidFill, DeckOutcome::Approximated);
                Some(first)
            }
            "bitmap" => {
                self.report
                    .record(DeckConstruct::NonSolidFill, DeckOutcome::Approximated);
                Some(None)
            }
            _ => None,
        }
    }

    /// The stroke `layers` set. `None` draws no outline. A width of zero is
    /// a hairline, which lands at the width PowerPoint gives a line with no
    /// width of its own.
    fn line(&self, layers: &[Layer<'_>]) -> Option<Line> {
        let get = |ns: Ns, name: &'static str| {
            self.index
                .first(layers, Prop::new(Props::Graphic, ns, name))
        };
        match get(Ns::Draw, "stroke") {
            None | Some("none") => None,
            Some(_) => Some(Line {
                colour: get(Ns::Svg, "stroke-color")
                    .and_then(colour)
                    .unwrap_or(Rgba::from_bits(0x0000_00FF)),
                width: get(Ns::Svg, "stroke-width")
                    .and_then(length)
                    .filter(|w| *w > PrintLength::<Pt>::ZERO)
                    .unwrap_or(PrintLength::<Pt>::new(0.75)),
            }),
        }
    }

    /// A frame: a text box, a picture, a table, a chart, an embedded object
    /// or a media clip. Each construct the deck lacks lands as its
    /// replacement picture where the file carries one.
    pub(super) fn frame(
        &mut self,
        frame: &Element,
        context: PageContext<'_>,
        out: &mut SlideOut,
    ) -> Result<(), PptxError> {
        let construct = if frame.child(Ns::Table, "table").is_some() {
            Some(DeckConstruct::Table)
        } else if let Some(object) = frame
            .child(Ns::Draw, "object")
            .or_else(|| frame.child(Ns::Draw, "object-ole"))
        {
            match self.object(frame, object)? {
                Object::Drawn(chart) => {
                    if let Some(at) = placed(frame) {
                        let _ = out.push(Item::Chart(Box::new(DeckChart {
                            name: frame
                                .attr_in(Ns::Draw, "name")
                                .unwrap_or_default()
                                .to_owned(),
                            at: at.placement(),
                            description: Validated::new(
                                frame
                                    .child(Ns::Svg, "desc")
                                    .map(Element::text)
                                    .unwrap_or_default(),
                            ),
                            chart: *chart,
                        })));
                        return self.count(out);
                    }
                    Some(DeckConstruct::Chart)
                }
                Object::Other(construct) => Some(construct),
            }
        } else if let Some(plugin) = frame.child(Ns::Draw, "plugin") {
            let mime = plugin.attr_in(Ns::Draw, "mime-type").unwrap_or_default();
            let href = plugin.attr_in(Ns::Xlink, "href").unwrap_or_default();
            let lower = href.to_ascii_lowercase();
            let audio_file = [
                ".mp3", ".wav", ".ogg", ".oga", ".m4a", ".flac", ".aac", ".wma",
            ]
            .iter()
            .any(|ext| lower.ends_with(ext));
            if mime.starts_with("audio/") || audio_file {
                self.report
                    .record(DeckConstruct::Audio, DeckOutcome::Dropped);
                return Ok(());
            }
            Some(DeckConstruct::Video)
        } else {
            None
        };
        if let Some(construct) = construct {
            let outcome = match self.picture(frame, out)? {
                Landed::Picture => DeckOutcome::Approximated,
                Landed::Nothing => DeckOutcome::Dropped,
            };
            self.report.record(construct, outcome);
            return Ok(());
        }
        if frame.child(Ns::Draw, "image").is_some() {
            if self.picture(frame, out)? == Landed::Nothing {
                self.report
                    .record(DeckConstruct::UnreadPicture, DeckOutcome::Dropped);
            }
            return Ok(());
        }
        if let Some(body) = frame.child(Ns::Draw, "text-box") {
            self.shape(frame, body, context, out)?;
        }
        Ok(())
    }

    /// What the object `object` of `frame` is. It is a chart when its class
    /// says so, or when its own content part holds one.
    fn object(&mut self, frame: &Element, object: &Element) -> Result<Object, PptxError> {
        let is_chart = frame.attr_in(Ns::Presentation, "class") == Some("chart");
        let part = object
            .attr_in(Ns::Xlink, "href")
            .map(|href| href.trim_start_matches("./").trim_end_matches('/'))
            .filter(|dir| !dir.is_empty() && !dir.contains(':'))
            .and_then(|dir| PartName::new(&format!("{dir}/content.xml")));
        let bytes = match part {
            Some(part) => self.package.part(&part)?,
            None => None,
        };
        // The codec reads a chart document and refuses any other.
        let reading = bytes.and_then(|bytes| odf::read(&bytes).ok());
        if reading.is_none() && !is_chart {
            return Ok(Object::Other(DeckConstruct::EmbeddedObject));
        }
        Ok(match met(reading, &mut self.report) {
            Met::Drawn(chart) => Object::Drawn(chart),
            Met::Foreign(kind) => Object::Other(DeckConstruct::ForeignChart(kind)),
            Met::Unread => Object::Other(DeckConstruct::Chart),
        })
    }

    /// The first PNG or JPEG picture of `frame`, stretched to its box.
    /// [`Landed::Nothing`] when the frame holds none the deck can carry.
    fn picture(&mut self, frame: &Element, out: &mut SlideOut) -> Result<Landed, PptxError> {
        let Some(at) = placed(frame) else {
            return Ok(Landed::Nothing);
        };
        for image in frame.elements().filter(|e| e.is(Ns::Draw, "image")) {
            let Some(href) = image.attr_in(Ns::Xlink, "href") else {
                continue;
            };
            let name = href.trim_start_matches("./");
            // A link to another file or to the web is no part of the package.
            if name.contains(':') {
                continue;
            }
            let Some(name) = PartName::new(name) else {
                continue;
            };
            let Some(bytes) = self.package.part(&name)? else {
                continue;
            };
            let Some(format) = picture_format(&bytes) else {
                continue;
            };
            self.picture_bytes = self.picture_bytes.plus(Count::of(bytes.as_bytes().len()));
            if self.picture_bytes > MAX_PICTURE_BYTES {
                return Err(PptxError::TooLarge);
            }
            let _ = out.push(Item::Picture(Picture {
                name: frame
                    .attr_in(Ns::Draw, "name")
                    .unwrap_or_default()
                    .to_owned(),
                at: at.placement(),
                format,
                bytes: bytes.into_role(),
            }));
            self.count(out)?;
            return Ok(Landed::Picture);
        }
        Ok(Landed::Nothing)
    }

    /// A connector: its route, its two ends and the shapes they hold.
    pub(super) fn connector(
        &mut self,
        connector: &Element,
        context: PageContext<'_>,
        out: &mut SlideOut,
    ) -> Result<(), PptxError> {
        let Some(frame) = placed(connector) else {
            return Ok(());
        };
        let route = match connector.attr_in(Ns::Draw, "type").unwrap_or("standard") {
            "line" => Route::Straight,
            "curve" => Route::Curved,
            _ => Route::Elbow,
        };
        let layers = Self::layers(connector, context.doc);
        let line = self.line(&layers).unwrap_or(Line {
            colour: Rgba::from_bits(0x0000_00FF),
            width: PrintLength::<Pt>::new(0.75),
        });
        let cap = |name: &'static str| match self
            .index
            .first(&layers, Prop::new(Props::Graphic, Ns::Draw, name))
        {
            Some(marker) if !marker.is_empty() => Cap::Arrow,
            _ => Cap::Plain,
        };
        let (start, end) = frame.ends();
        let attach = |shape: &str, glue: &str, at: SlidePoint| -> Option<Attachment> {
            if context.owner != Owner::Own {
                return None;
            }
            let id = connector.attr_in(Ns::Draw, shape)?;
            let item = out
                .ids
                .iter()
                .find(|(held, ..)| held == id)
                .map(|(_, at, _)| *at)?;
            let placement = match out.items.get(item.to_usize()) {
                Some(Item::Shape(shape)) => shape.at,
                _ => return None,
            };
            let site = match connector.attr_in(Ns::Draw, glue) {
                Some("0") => Site::Top,
                Some("1") => Site::Right,
                Some("2") => Site::Bottom,
                Some("3") => Site::Left,
                _ => nearest_site(&placement, at),
            };
            Some(Attachment { item, site })
        };
        let connector = Connector {
            name: connector
                .attr_in(Ns::Draw, "name")
                .unwrap_or_default()
                .to_owned(),
            route,
            start: ConnectorEnd {
                at: start,
                attached: attach("start-shape", "start-glue-point", start),
            },
            end: ConnectorEnd {
                at: end,
                attached: attach("end-shape", "end-glue-point", end),
            },
            line,
            start_cap: cap("marker-start"),
            end_cap: cap("marker-end"),
        };
        let _ = out.push(Item::Connector(connector));
        self.count(out)
    }
}
