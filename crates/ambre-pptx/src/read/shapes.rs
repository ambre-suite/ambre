//! The items of a tree: shapes, their geometry and text, pictures, graphic
//! frames and connectors.

use ambre_core::{Count, PrintLength, Pt, Rgba};

use super::bounds::MAX_PICTURE_BYTES;
use super::frame::{Frame, Transform, custom_path};
use super::graphic;
use super::package::target;
use super::placeholders::{PlaceholderKind, placeholder};
use super::state::{Context, Inherited, Reader, SlideOut};
use super::values::{line_of, name_of, picture_format, shape_id, sites_of};
use super::xml::{Element, Node, Ns};
use crate::PptxError;
use crate::model::{
    Attachment, Cap, Connector, ConnectorEnd, Geometry, Item, Line, Picture, Route, Shape, Site,
};
use crate::report::{DeckConstruct, DeckOutcome};

impl Reader<'_> {
    /// A shape: its outline, its paint and its text. A placeholder of the
    /// slide takes the place and the paint its layout and master give it.
    pub(super) fn shape(
        &mut self,
        sp: &Element,
        context: &Context<'_>,
        transform: Transform,
        out: &mut SlideOut,
    ) -> Result<(), PptxError> {
        let ph = placeholder(sp);
        if ph.is_some() && context.inherited != Inherited::Own {
            return Ok(());
        }
        let inherited: Vec<&Element> = ph
            .as_ref()
            .map(|ph| context.chain.placeholders(ph))
            .unwrap_or_default();
        let props = sp.child(Ns::P, "spPr");
        let xfrm = props.and_then(|p| p.child(Ns::A, "xfrm")).or_else(|| {
            inherited
                .iter()
                .find_map(|s| s.child(Ns::P, "spPr")?.child(Ns::A, "xfrm"))
        });
        let Some(box_) = xfrm.and_then(Frame::of) else {
            return Ok(());
        };
        let box_ = transform.frame(box_);
        let style = sp.child(Ns::P, "style");
        let mut fill = props.and_then(|p| self.fill(p, context.palette));
        for s in &inherited {
            if fill.is_none() {
                fill = s
                    .child(Ns::P, "spPr")
                    .and_then(|p| self.fill(p, context.palette));
            }
        }
        let fill = fill.unwrap_or_else(|| {
            style
                .and_then(|s| s.child(Ns::A, "fillRef"))
                .filter(|r| r.attr("idx").is_some_and(|i| i != "0"))
                .and_then(|r| context.palette.first(r))
        });
        let line = line_of(props, style, context.palette);
        let text = sp
            .child(Ns::P, "txBody")
            .and_then(|body| self.text(body, ph.as_ref(), &inherited, style, context));
        if let (Some(ph), Some(text)) = (&ph, &text)
            && matches!(
                ph.kind,
                PlaceholderKind::Title | PlaceholderKind::CentredTitle
            )
            && out.title.is_none()
        {
            out.title = text.first_line();
        }
        // A placeholder the slide leaves empty draws nothing on the slide.
        if ph.is_some() && text.is_none() && fill.is_none() && line.is_none() {
            return Ok(());
        }
        let geometry = self.geometry(props, &box_);
        let name = name_of(sp, "nvSpPr");
        let id = shape_id(sp, "nvSpPr");
        let at = out.push(Item::Shape(Shape {
            name,
            at: box_.placement(),
            geometry,
            fill,
            line,
            text,
        }));
        self.count(out)?;
        if context.inherited == Inherited::Own
            && let Some(id) = id
        {
            out.ids.push((id, at, sites_of(props)));
        }
        Ok(())
    }

    /// The outline `props` names, in the box it fills. An outline the model
    /// lacks lands as its box, and the report names it.
    fn geometry(&mut self, props: Option<&Element>, frame: &Frame) -> Geometry {
        let Some(props) = props else {
            return Geometry::Rect;
        };
        if let Some(custom) = props.child(Ns::A, "custGeom") {
            return match custom_path(custom, frame) {
                Some((path, exact)) => {
                    if !exact {
                        self.report
                            .record(DeckConstruct::PresetShape, DeckOutcome::Approximated);
                    }
                    Geometry::Freeform(path)
                }
                None => Geometry::Rect,
            };
        }
        let Some(preset) = props.child(Ns::A, "prstGeom") else {
            return Geometry::Rect;
        };
        // The length of the first adjust value: a share of the shorter edge, in
        // 100 000ths, or the one the preset starts on.
        let own = preset
            .child(Ns::A, "avLst")
            .and_then(|list| list.elements().find(|g| g.attr("name") == Some("adj")))
            .and_then(|g| g.attr("fmla"))
            .and_then(|f| f.strip_prefix("val "))
            .and_then(|v| v.trim().parse::<f32>().ok());
        let shorter = frame.width.min(frame.height);
        let adjust =
            |start: f32| PrintLength::<Pt>::new(shorter.get() * own.unwrap_or(start) / 100_000.0);
        // A value past the edge of its preset draws at that edge.
        let held = |length: PrintLength<Pt>, most: PrintLength<Pt>| {
            length.min(most).max(PrintLength::<Pt>::ZERO)
        };
        match preset.attr("prst").unwrap_or("rect") {
            "rect" => Geometry::Rect,
            "roundRect" => Geometry::RoundRect {
                radius: adjust(16_667.0),
            },
            "diamond" | "flowChartDecision" => Geometry::Diamond,
            "parallelogram" => Geometry::Parallelogram {
                lean: held(adjust(25_000.0), frame.width),
            },
            // The flow chart presets take a fixed share of the box.
            "flowChartInputOutput" => Geometry::Parallelogram {
                lean: frame.width * 0.2,
            },
            "hexagon" => Geometry::Hexagon {
                lean: held(adjust(25_000.0), frame.width * 0.5),
            },
            "flowChartPreparation" => Geometry::Hexagon {
                lean: frame.width * 0.2,
            },
            // The value is the whole height of the lid.
            "can" => Geometry::Cylinder {
                lid: held(adjust(25_000.0), frame.height * 0.5) * 0.5,
            },
            "flowChartMagneticDisk" => Geometry::Cylinder {
                lid: frame.height * (1.0 / 6.0),
            },
            "ellipse" => Geometry::Ellipse,
            "triangle" => Geometry::Triangle,
            "line" | "straightConnector1" => frame.line(),
            _ => {
                self.report
                    .record(DeckConstruct::PresetShape, DeckOutcome::Approximated);
                Geometry::Rect
            }
        }
    }

    /// A picture, PNG or JPEG. A video lands as its poster frame, an audio
    /// clip as nothing, and a picture of another encoding as nothing.
    pub(super) fn picture(
        &mut self,
        pic: &Element,
        context: &Context<'_>,
        transform: Transform,
        out: &mut SlideOut,
    ) -> Result<(), PptxError> {
        let media = pic.path(Ns::P, &["nvPicPr", "nvPr"]);
        if media.is_some_and(|m| m.child(Ns::A, "audioFile").is_some()) {
            self.report
                .record(DeckConstruct::Audio, DeckOutcome::Dropped);
            return Ok(());
        }
        let video = media.is_some_and(|m| {
            m.child(Ns::A, "videoFile").is_some() || m.child(Ns::A, "quickTimeFile").is_some()
        });
        let Some(frame) = pic
            .child(Ns::P, "spPr")
            .and_then(|p| p.child(Ns::A, "xfrm"))
            .and_then(Frame::of)
        else {
            return Ok(());
        };
        let embed = pic
            .child(Ns::P, "blipFill")
            .and_then(|b| b.child(Ns::A, "blip"))
            .and_then(|b| b.attr_in(Ns::R, "embed"));
        let picture = match embed.and_then(|id| target(&context.part.targets, id)) {
            Some(name) => self.package.part(&name)?,
            None => None,
        };
        let format = picture.as_ref().and_then(picture_format);
        let (Some(bytes), Some(format)) = (picture, format) else {
            let construct = if video {
                DeckConstruct::Video
            } else {
                DeckConstruct::UnreadPicture
            };
            self.report.record(construct, DeckOutcome::Dropped);
            return Ok(());
        };
        if video {
            self.report
                .record(DeckConstruct::Video, DeckOutcome::Approximated);
        }
        self.picture_bytes = self.picture_bytes.plus(Count::of(bytes.as_bytes().len()));
        if self.picture_bytes > MAX_PICTURE_BYTES {
            return Err(PptxError::TooLarge);
        }
        let _ = out.push(Item::Picture(Picture {
            name: name_of(pic, "nvPicPr"),
            at: transform.frame(frame).placement(),
            format,
            bytes: bytes.into_role(),
        }));
        self.count(out)
    }

    /// A graphic frame: a table, a chart, a SmartArt or an embedded object.
    /// A table lands as its cells. An
    /// embedded object lands as its preview, and a SmartArt as nothing.
    pub(super) fn frame(
        &mut self,
        frame: &Element,
        context: &Context<'_>,
        transform: Transform,
        out: &mut SlideOut,
    ) -> Result<(), PptxError> {
        let data = frame.path(Ns::A, &["graphic", "graphicData"]);
        let uri = data.and_then(|d| d.attr("uri")).unwrap_or_default();
        let construct = match uri.rsplit('/').next().unwrap_or_default() {
            "table" => DeckConstruct::Table,
            "chart" => DeckConstruct::Chart,
            "diagram" => DeckConstruct::SmartArt,
            "ole" => DeckConstruct::EmbeddedObject,
            _ => {
                if uri.contains("chart") {
                    DeckConstruct::Chart
                } else {
                    DeckConstruct::EmbeddedObject
                }
            }
        };
        let held = match (construct, data) {
            (DeckConstruct::Table, Some(data)) => match data.child(Ns::A, "tbl") {
                Some(tbl) => self.table(frame, tbl, context, transform, out)?,
                None => graphic::Landed::Nothing,
            },
            // A chart names itself in the report, by its kind.
            (DeckConstruct::Chart, Some(data)) => {
                return self.chart(frame, data, context, transform, out);
            }
            _ => graphic::Landed::Nothing,
        };
        if held == graphic::Landed::Held {
            self.report.record(construct, DeckOutcome::Approximated);
            return Ok(());
        }
        // An embedded object written by a newer PowerPoint carries its
        // preview as a picture inside the object.
        let preview = data
            .and_then(|d| d.child(Ns::P, "oleObj"))
            .and_then(|o| o.child(Ns::P, "pic"));
        if let (Some(pic), Some(xfrm)) = (preview, frame.child(Ns::P, "xfrm")) {
            let before = out.items.len();
            let mut placed = pic.clone();
            // The preview fills the frame of the object.
            if let Some(Node::Element(props)) = placed
                .children
                .iter_mut()
                .find(|n| matches!(n, Node::Element(e) if e.is(Ns::P, "spPr")))
            {
                props
                    .children
                    .retain(|n| !matches!(n, Node::Element(e) if e.is(Ns::A, "xfrm")));
                props.children.insert(0, Node::Element(xfrm.clone()));
            }
            self.picture(&placed, context, transform, out)?;
            if out.items.len() > before {
                self.report.record(construct, DeckOutcome::Approximated);
                return Ok(());
            }
        }
        self.report.record(construct, DeckOutcome::Dropped);
        Ok(())
    }

    /// A connector: its route, its two ends and the shapes they hold.
    pub(super) fn connector(
        &mut self,
        cxn: &Element,
        context: &Context<'_>,
        transform: Transform,
        out: &mut SlideOut,
    ) -> Result<(), PptxError> {
        let props = cxn.child(Ns::P, "spPr");
        let Some(raw) = props.and_then(|p| p.child(Ns::A, "xfrm")) else {
            return Ok(());
        };
        let Some(frame) = Frame::of(raw) else {
            return Ok(());
        };
        let frame = transform.frame(frame);
        let route = match props
            .and_then(|p| p.child(Ns::A, "prstGeom"))
            .and_then(|g| g.attr("prst"))
            .unwrap_or("straightConnector1")
        {
            p if p.starts_with("bentConnector") => Route::Elbow,
            p if p.starts_with("curvedConnector") => Route::Curved,
            _ => Route::Straight,
        };
        let style = cxn.child(Ns::P, "style");
        let line = line_of(props, style, context.palette).unwrap_or(Line {
            colour: Rgba::from_bits(0x0000_00FF),
            width: PrintLength::<Pt>::new(0.75),
        });
        let ln = props.and_then(|p| p.child(Ns::A, "ln"));
        let cap = |which: &str| {
            ln.and_then(|l| l.child(Ns::A, which))
                .and_then(|e| e.attr("type"))
                .map_or(Cap::Plain, |t| {
                    if t == "none" { Cap::Plain } else { Cap::Arrow }
                })
        };
        let ends = cxn.path(Ns::P, &["nvCxnSpPr", "cNvCxnSpPr"]);
        let attach = |which: &str| -> Option<Attachment> {
            if context.inherited != Inherited::Own {
                return None;
            }
            let end = ends?.child(Ns::A, which)?;
            let id = end.attr("id")?;
            let (_, item, sites) = out.ids.iter().find(|(held, ..)| held == id)?;
            let index = end
                .attr("idx")
                .and_then(|i| i.parse::<u8>().ok())
                .unwrap_or(0);
            Some(Attachment {
                item: *item,
                site: sites.get(usize::from(index)).copied().unwrap_or(Site::Top),
            })
        };
        let (start, end) = frame.ends();
        let connector = Connector {
            name: name_of(cxn, "nvCxnSpPr"),
            route,
            start: ConnectorEnd {
                at: start,
                attached: attach("stCxn"),
            },
            end: ConnectorEnd {
                at: end,
                attached: attach("endCxn"),
            },
            line,
            start_cap: cap("headEnd"),
            end_cap: cap("tailEnd"),
        };
        let _ = out.push(Item::Connector(connector));
        self.count(out)
    }
}
