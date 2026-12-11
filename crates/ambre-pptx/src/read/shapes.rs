//! The items of a tree: shapes, their geometry and text, pictures, graphic
//! frames and connectors.

use ambre_core::{Count, PrintLength, Pt, Rgba, Slant, Strikethrough, Underline, Weight};

use super::bounds::MAX_PICTURE_BYTES;
use super::frame::{Frame, Transform, custom_path};
use super::graphic;
use super::package::{DEFAULT_INSET, DEFAULT_TEXT_SIZE, length, target};
use super::placeholders::{Placeholder, PlaceholderKind, placeholder};
use super::state::{Context, Inherited, Reader, SlideOut};
use super::style::{self, RunStyle};
use super::values::{line_of, name_of, paragraphs, picture_format, same_look, shape_id, site_of};
use super::xml::{Element, Node, Ns};
use crate::PptxError;
use crate::model::{
    Attachment, Cap, Connector, ConnectorEnd, Geometry, Item, Line, Picture, Route, Shape,
    TextAlign, TextAnchor, TextBody,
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
            out.title = text.text.lines().next().map(str::to_owned);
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
            out.ids.push((id, at));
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
        match preset.attr("prst").unwrap_or("rect") {
            "rect" => Geometry::Rect,
            "roundRect" => {
                let adjust = preset
                    .child(Ns::A, "avLst")
                    .and_then(|list| list.elements().find(|g| g.attr("name") == Some("adj")))
                    .and_then(|g| g.attr("fmla"))
                    .and_then(|f| f.strip_prefix("val "))
                    .and_then(|v| v.trim().parse::<f32>().ok())
                    .unwrap_or(16_667.0);
                let shorter = frame.width.min(frame.height);
                Geometry::RoundRect {
                    radius: PrintLength::<Pt>::new(shorter.get() * adjust / 100_000.0),
                }
            }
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

    /// The text of a shape, in the style its chain gives its first run.
    /// `None` for a body with no character to show.
    pub(super) fn text(
        &mut self,
        body: &Element,
        ph: Option<&Placeholder>,
        inherited: &[&Element],
        style: Option<&Element>,
        context: &Context<'_>,
    ) -> Option<TextBody> {
        let text = paragraphs(body).join("\n");
        if text.trim().is_empty() {
            return None;
        }
        let palette = context.palette;
        let first_paragraph = body.elements().find(|p| p.is(Ns::A, "p"));
        let level = first_paragraph
            .and_then(|p| p.child(Ns::A, "pPr"))
            .and_then(|p| p.attr("lvl"))
            .and_then(|l| l.parse::<usize>().ok())
            .unwrap_or(0);
        let level_name = style::level_name(level);
        // The level elements of the chain, highest first. The paragraph's
        // own comes first, then the list styles of the shape, the layout and
        // the master, then the defaults and the master's text styles. Each
        // is borrowed from its part: a master's level is read per shape and
        // never copied (`W305`).
        let mut levels: Vec<&Element> = Vec::new();
        if let Some(own) = first_paragraph.and_then(|p| p.child(Ns::A, "pPr")) {
            levels.push(own);
        }
        levels.extend(
            body.child(Ns::A, "lstStyle")
                .and_then(|l| l.child(Ns::A, level_name)),
        );
        for s in inherited {
            if let Some(b) = s.child(Ns::P, "txBody") {
                levels.extend(
                    b.child(Ns::A, "lstStyle")
                        .and_then(|l| l.child(Ns::A, level_name)),
                );
            }
        }
        if ph.is_none()
            && let Some(defaults) = context.defaults.and_then(|d| d.child(Ns::A, level_name))
        {
            levels.push(defaults);
        }
        let master_style = context.chain.master.as_ref().and_then(|m| {
            let styles = m.root.child(Ns::P, "txStyles")?;
            let which = match ph.map(|ph| ph.kind) {
                Some(PlaceholderKind::Title | PlaceholderKind::CentredTitle) => "titleStyle",
                Some(PlaceholderKind::Body | PlaceholderKind::Other) => "bodyStyle",
                None => "otherStyle",
            };
            styles.child(Ns::P, which)?.child(Ns::A, level_name)
        });
        levels.extend(master_style);
        let mut chain_style = RunStyle::default();
        for level in levels.iter().rev() {
            if let Some(def) = level.child(Ns::A, "defRPr") {
                chain_style = RunStyle::read(def, palette).over(chain_style);
            }
        }
        if let Some(colour) = style
            .and_then(|s| s.child(Ns::A, "fontRef"))
            .and_then(|r| palette.first(r))
        {
            chain_style.colour = chain_style.colour.or(Some(colour));
        }
        let runs: Vec<RunStyle> = body
            .elements()
            .filter(|p| p.is(Ns::A, "p"))
            .flat_map(|p| {
                p.elements()
                    .filter(|r| r.is(Ns::A, "r") || r.is(Ns::A, "fld"))
            })
            .filter(|r| {
                r.child(Ns::A, "t")
                    .is_some_and(|t| !t.text().trim().is_empty())
            })
            .map(|r| {
                r.child(Ns::A, "rPr")
                    .map(|props| RunStyle::read(props, palette))
                    .unwrap_or_default()
            })
            .collect();
        let first = runs.first().cloned().unwrap_or_default();
        if runs.iter().skip(1).any(|r| !same_look(r, &first)) {
            self.report
                .record(DeckConstruct::RichText, DeckOutcome::Approximated);
        }
        let resolved = first.over(chain_style);
        let scale = body
            .child(Ns::A, "bodyPr")
            .and_then(|b| b.child(Ns::A, "normAutofit"))
            .and_then(|a| a.attr("fontScale"))
            .and_then(|s| s.parse::<f32>().ok())
            .map_or(1.0, |s| (s / 100_000.0).clamp(0.01, 1.0));
        let size = resolved.size.unwrap_or(DEFAULT_TEXT_SIZE);
        let align = levels
            .iter()
            .find_map(|l| l.attr("algn"))
            .map_or(TextAlign::Left, |a| {
                if a == "ctr" {
                    TextAlign::Centre
                } else {
                    TextAlign::Left
                }
            });
        let body_props = std::iter::once(body)
            .chain(inherited.iter().filter_map(|s| s.child(Ns::P, "txBody")))
            .filter_map(|b| b.child(Ns::A, "bodyPr"));
        let anchor =
            body_props
                .clone()
                .find_map(|b| b.attr("anchor"))
                .map_or(TextAnchor::Top, |a| {
                    if a == "ctr" {
                        TextAnchor::Middle
                    } else {
                        TextAnchor::Top
                    }
                });
        let inset = body_props
            .clone()
            .find_map(|b| length(b, "lIns"))
            .unwrap_or(DEFAULT_INSET);
        Some(TextBody {
            text,
            typeface: resolved.typeface.unwrap_or_default(),
            size: PrintLength::<Pt>::new(size.get() * scale),
            colour: resolved.colour.unwrap_or(Rgba::from_bits(0x0000_00FF)),
            weight: resolved.weight.unwrap_or(Weight::Regular),
            slant: resolved.slant.unwrap_or(Slant::Upright),
            underline: resolved.underline.unwrap_or(Underline::Plain),
            strikethrough: resolved.strikethrough.unwrap_or(Strikethrough::Plain),
            anchor,
            align,
            inset,
        })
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
    /// A table lands as its cells and a chart as the text of its values. An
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
            (DeckConstruct::Chart, Some(data)) => {
                self.chart(frame, data, context, transform, out)?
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
            let item = out
                .ids
                .iter()
                .find(|(held, _)| held == id)
                .map(|(_, at)| *at)?;
            let index = end
                .attr("idx")
                .and_then(|i| i.parse::<u8>().ok())
                .unwrap_or(0);
            let geometry = match out.items.get(item.to_usize()) {
                Some(Item::Shape(shape)) => Some(&shape.geometry),
                _ => None,
            };
            Some(Attachment {
                item,
                site: site_of(geometry, index),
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
