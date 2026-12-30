//! A presentation file as frames of the deck (`toile-pptx-import`): the
//! board side of the map from the model of `ambre-pptx`.
//!
//! A reader of the Office module reads the file into a deck. Each slide
//! carries what its master and its layout draw, so the map knows no master.
//! Every reader of a presentation format answers one deck and one report.
//! So a PowerPoint file and an OpenDocument presentation of the same content
//! land as the same frames.
//!
//! | In the deck | On the board | Outcome |
//! | :--- | :--- | :--- |
//! | a slide | a frame of the slide size, its background as its fill, at the end of the deck | carried |
//! | the notes of a slide | the speaker notes of its frame | carried |
//! | a rectangle, an ellipse, a triangle, a line | the shape of the same name, with its fill and its line | carried |
//! | a rounded rectangle | a rectangle with that corner radius | carried |
//! | a freeform path | a vector path of the same steps | carried |
//! | the text of a painted rectangle, ellipse or triangle | the label of the shape | carried |
//! | the text of any other shape | a text element over the shape, left editable | carried |
//! | a picture, PNG or JPEG | a picture and its blob | carried |
//! | a chart | a chart of the same values and settings | carried |
//! | the values of a chart past the bound of its table | nothing | dropped |
//! | a connector bound to two shapes | a connector between them | carried |
//! | a connector with a free end | a line between its two ends | approximated |
//! | the runs of a text, its alignment, its place in height, its lists | the same | carried |
//! | a JPEG picture the module could not decode | nothing | dropped |
//!
//! Every slide lands one point to one world unit, the frames side by side
//! in deck order. The report of the reader joins the report of the map, so
//! the user reads one list.

use ambre_bus::interop::{FileFormat, Outcome};
use ambre_chart::ChartLoss;
use ambre_core::hash::HashMap;
use ambre_core::index::Pos;
use ambre_core::{Body, Count, Elements, FontSize, PrintLength, Pt, Px, Rgba, StoredBoard};
use ambre_pptx::model::{
    Cap, Connector, DeckChart, Geometry, ImportedDeck, Item, Line, PathSegment, Picture, Placement,
    Route, Shape, Site, SlidePoint, TextBody,
};
use ambre_pptx::report::{DeckConstruct, DeckOutcome};
use kurbo::{BezPath, Point, Rect, Shape as _, Size};

use super::chart_file::{TableRoom, chart_of_file};
use super::raster::picture_blob;
use super::{
    ImportBatch, ImportConnector, ImportElement, ImportError, ImportFrame, ImportRef, Limits,
};
use crate::logic::command::{ImportSlot, InitContent, MediaRef, ToileCommand};
use crate::logic::document::values::{
    Anchor, ElementKind, ElementStyle, EndCaps, FlowShape, PathType, ShapeKind,
};
use crate::message::{Cap as EndCap, FontSizeChoice, ToileConstruct};
use crate::ui::walk::TextHost;

/// The space between two frames of an imported deck, as a share of the
/// slide width.
const SLIDE_GAP: f64 = 0.1;

/// The board side of a deck a reader read: its frames, in deck order, and
/// what the reader and the map lost. `thumbs` holds one entry per picture
/// of the deck, in slide order then item order, as the module answered it.
///
/// # Errors
///
/// [`ImportError::TooManyElements`] past the element bound of `limits`,
/// [`ImportError::ImageTooLarge`] for a picture past its size bound, and
/// [`ImportError::Decode`] for a PNG picture that does not decode. No
/// command survives an error: the batch is atomic.
pub fn import_deck(
    read: &ImportedDeck,
    thumbs: &[Option<ambre_convert::images::Pixels>],
    format: FileFormat,
    limits: &Limits,
) -> Result<ImportBatch, ImportError> {
    let mut map = DeckMap {
        batch: ImportBatch::new(format),
        limits,
        thumbs: thumbs.iter(),
        media: HashMap::default(),
    };
    for entry in read.report.entries() {
        let outcome = match entry.outcome {
            DeckOutcome::Approximated => Outcome::Approximated,
            DeckOutcome::Dropped => Outcome::Dropped,
        };
        map.batch.report.record_count(
            ToileConstruct::Deck(entry.construct),
            outcome,
            Count::<ambre_bus::interop::Occurrences>::new(entry.count.get()),
        );
    }
    let width = f64::from(read.deck.size.width.get());
    let height = f64::from(read.deck.size.height.get());
    for (index, slide) in read.deck.slides.iter().enumerate() {
        let origin = Point::new(index as f64 * width * (1.0 + SLIDE_GAP), 0.0);
        let frame = map.push(
            ElementKind::Frame,
            map.limits
                .clamp_rect(Rect::from_origin_size(origin, Size::new(width, height))),
            InitContent::None,
            Some(ElementStyle {
                fill: Some(slide.background.unwrap_or(Rgba::from_bits(0xFFFF_FFFF))),
                ..ElementStyle::default()
            }),
        )?;
        let mut members = Vec::with_capacity(slide.items.len());
        // The slot each item of the slide landed in, the one a connector
        // names its end by.
        let mut slots: Vec<Option<Pos<ImportElement>>> = Vec::with_capacity(slide.items.len());
        for item in &slide.items {
            let landed = match item {
                Item::Shape(shape) => map.shape(shape, origin, &mut members)?,
                Item::Picture(picture) => {
                    let landed = map.picture(picture, origin)?;
                    members.extend(landed);
                    landed
                }
                Item::Chart(chart) => {
                    let landed = map.chart(chart, slide.background, origin)?;
                    members.push(landed);
                    Some(landed)
                }
                Item::Connector(connector) => {
                    map.connector(connector, origin, &slots)?;
                    None
                }
            };
            slots.push(landed);
        }
        if !slide.notes.trim().is_empty() {
            map.batch
                .report
                .record(ToileConstruct::SpeakerNotes, Outcome::Carried);
        }
        map.batch.frames.push(ImportFrame {
            frame,
            members: members.into_iter().map(ImportRef::Slot).collect(),
            name: slide.name.clone(),
            notes: Some(slide.notes.clone()),
        });
    }
    if map.batch.commands.is_empty() {
        return Err(ImportError::Empty);
    }
    Ok(map.batch)
}

/// The walk of one deck: the batch it fills, and the pictures it met.
struct DeckMap<'a> {
    batch: ImportBatch,
    limits: &'a Limits,
    thumbs: std::slice::Iter<'a, Option<ambre_convert::images::Pixels>>,
    /// The media slot of each picture already in the batch, by its bytes.
    /// A logo on the master lands as one blob, on any number of slides.
    media: HashMap<&'a ambre_core::Payload<ambre_pptx::model::PictureBytes>, Pos<ImportSlot>>,
}

impl<'a> DeckMap<'a> {
    /// Add the create of one element, and answer its slot.
    fn push(
        &mut self,
        kind: ElementKind,
        rect: Rect,
        content: InitContent,
        style: Option<ElementStyle>,
    ) -> Result<Pos<ImportElement>, ImportError> {
        // A connector counts against the bound as an element does: a file of
        // two shapes and a million links stays inside it (`TOILE-322`, audit
        // `W466`).
        self.limits.check_element_count(Count::<Elements>::of(
            self.batch.commands.len() + self.batch.connectors.len(),
        ))?;
        let slot = Pos::<ImportElement>::from_usize(self.batch.commands.len());
        self.batch.commands.push(ToileCommand::CreateElement {
            kind,
            at: rect.origin(),
            size: Size::new(rect.width(), rect.height()),
            content,
            fill: None,
            correlate: None,
        });
        self.batch.styles.push(style);
        Ok(slot)
    }

    /// Turn the element at `slot` by the rotation of `at`.
    fn turn(&mut self, slot: Pos<ImportElement>, at: &Placement) {
        // A rotation that is not finite reads as none, as the board import
        // reads it (`TOILE-321`, audit `W470`).
        if at.rotation == ambre_core::Radians::ZERO || !at.rotation.is_finite() {
            return;
        }
        let rank = slot.to_usize();
        if self.batch.turns.len() <= rank {
            self.batch.turns.resize(rank + 1, ambre_core::Radians::ZERO);
        }
        if let Some(turn) = self.batch.turns.get_mut(rank) {
            *turn = at.rotation;
        }
    }

    /// The world rect of `at` on the slide whose corner is `origin`.
    fn rect(&self, at: &Placement, origin: Point) -> Rect {
        let corner = point(at.origin, origin);
        self.limits.clamp_rect(Rect::from_origin_size(
            corner,
            Size::new(f64::from(at.width.get()), f64::from(at.height.get())),
        ))
    }

    /// A shape, and the text it holds. A painted rectangle, ellipse or
    /// triangle takes a text centred across and down as its label, as the
    /// board draws one (`TOILE-IO-203`). Any other text of a painted shape
    /// stays a text element above it, where it stood (`TOILE-IO-204`). A
    /// text box with no paint lands as its text alone. Answers the slot a
    /// connector holds on to: the shape's, or the text's for a text box.
    fn shape(
        &mut self,
        shape: &Shape,
        origin: Point,
        members: &mut Vec<Pos<ImportElement>>,
    ) -> Result<Option<Pos<ImportElement>>, ImportError> {
        let rect = self.rect(&shape.at, origin);
        let painted = shape.fill.is_some() || shape.line.is_some();
        let mut held = None;
        let mut text = shape.text.as_ref();
        if painted || text.is_none() {
            let (kind, corner) = match &shape.geometry {
                Geometry::Rect => (ShapeKind::Rect, None),
                Geometry::RoundRect { radius } => (ShapeKind::Rect, Some(radius.get())),
                Geometry::Ellipse => (ShapeKind::Ellipse, None),
                Geometry::Triangle => (ShapeKind::Triangle, None),
                Geometry::Diamond => (ShapeKind::Flow(FlowShape::Diamond), None),
                Geometry::Parallelogram { .. } => (ShapeKind::Flow(FlowShape::Parallelogram), None),
                Geometry::Hexagon { .. } => (ShapeKind::Flow(FlowShape::Hexagon), None),
                Geometry::Cylinder { .. } => (ShapeKind::Flow(FlowShape::Cylinder), None),
                Geometry::Line => (ShapeKind::Line, None),
                Geometry::Freeform(_) => (ShapeKind::Path, None),
            };
            // The board draws one slant and one lid. A file that sets another
            // lands on the nearest shape, and the report says so.
            let set = match &shape.geometry {
                Geometry::Parallelogram { lean } | Geometry::Hexagon { lean } => {
                    Some((*lean, FlowShape::lean(rect)))
                }
                Geometry::Cylinder { lid } => Some((*lid, FlowShape::half_lid(rect))),
                _ => None,
            };
            if set.is_some_and(|(file, ours)| (f64::from(file.get()) - ours.get()).abs() > 0.5) {
                self.batch.report.record(
                    ToileConstruct::Deck(DeckConstruct::PresetShape),
                    Outcome::Approximated,
                );
            }
            let content = match &shape.geometry {
                Geometry::Freeform(steps) => InitContent::Path(self.path(steps, origin)),
                _ => InitContent::None,
            };
            let rect = match &content {
                InitContent::Path(path) => self.limits.clamp_rect(path.bounding_box()),
                _ => rect,
            };
            let mut style = ElementStyle {
                fill: shape.fill,
                stroke: shape.line.map(|l| l.colour),
                stroke_w: shape.line.map_or(Px::<StoredBoard>::ZERO, |l| {
                    Px::<StoredBoard>::new(l.width.get())
                }),
                corner: corner.map_or(Px::<StoredBoard>::ZERO, Px::<StoredBoard>::new),
                ..ElementStyle::default()
            };
            let kind = ElementKind::Shape(kind);
            let label = text.filter(|body| kind.carries_body() && !body.text.text().is_empty());
            let content = match label {
                Some(body) => {
                    text_style(body, TextHost::Shape, &mut style);
                    text = None;
                    InitContent::Text(board_body(&body.text))
                }
                None => content,
            };
            let slot = self.push(kind, rect, content, Some(style))?;
            self.turn(slot, &shape.at);
            members.push(slot);
            held = Some(slot);
        }
        if let Some(text) = text {
            let slot = self.text(text, rect)?;
            self.turn(slot, &shape.at);
            members.push(slot);
            held.get_or_insert(slot);
        }
        Ok(held)
    }

    /// A text element in the style of `text`, filling `rect`.
    fn text(&mut self, text: &TextBody, rect: Rect) -> Result<Pos<ImportElement>, ImportError> {
        let mut style = ElementStyle {
            fill: None,
            stroke: None,
            stroke_w: Px::<StoredBoard>::ZERO,
            ..ElementStyle::default()
        };
        text_style(text, TextHost::Text, &mut style);
        self.push(
            ElementKind::Text,
            rect,
            InitContent::Text(board_body(&text.text)),
            Some(style),
        )
    }

    /// The world path of the steps of a freeform, on the slide whose corner
    /// is `origin`.
    fn path(&self, steps: &[PathSegment], origin: Point) -> BezPath {
        let at = |p: SlidePoint| self.limits.clamp_point(point(p, origin));
        let mut path = BezPath::new();
        for step in steps {
            match *step {
                PathSegment::MoveTo(p) => path.move_to(at(p)),
                PathSegment::LineTo(p) => path.line_to(at(p)),
                PathSegment::QuadTo { control, end } => path.quad_to(at(control), at(end)),
                PathSegment::CubicTo { first, second, end } => {
                    path.curve_to(at(first), at(second), at(end));
                }
                PathSegment::Close => path.close_path(),
            }
        }
        path
    }

    /// A picture and its blob. A blob the batch already holds is shared. A
    /// picture whose thumbnail the module could not decode lands as nothing.
    fn picture(
        &mut self,
        picture: &'a Picture,
        origin: Point,
    ) -> Result<Option<Pos<ImportElement>>, ImportError> {
        let Some(thumb) = self.thumbs.next().and_then(Option::as_ref) else {
            return Ok(self.unread());
        };
        let bytes = &picture.bytes;
        let media = match self.media.get(bytes) {
            Some(slot) => *slot,
            None => {
                let slot = Pos::<ImportSlot>::from_usize(self.batch.media.len());
                let file: ambre_core::Payload<ambre_client_core::FileBytes> =
                    picture.bytes.clone().into_role();
                let reference = MediaRef::Pending(slot);
                let blob = picture_blob(&file, thumb, self.limits, reference)?;
                self.batch.media.push(blob);
                self.media.insert(bytes, slot);
                slot
            }
        };
        let rect = self.rect(&picture.at, origin);
        let slot = self.push(
            ElementKind::Image,
            rect,
            InitContent::Image(MediaRef::Pending(media)),
            None,
        )?;
        self.turn(slot, &picture.at);
        Ok(Some(slot))
    }

    /// A chart, on the ground of its slide: a file draws it with no ground of
    /// its own.
    fn chart(
        &mut self,
        chart: &DeckChart,
        ground: Option<Rgba>,
        origin: Point,
    ) -> Result<Pos<ImportElement>, ImportError> {
        let (content, room) = chart_of_file(&chart.chart, &chart.description);
        if room == TableRoom::Cut {
            self.batch.report.record(
                ToileConstruct::Deck(DeckConstruct::ChartPart(ChartLoss::LongSeries)),
                Outcome::Dropped,
            );
        }
        let style = ElementStyle {
            fill: ground,
            stroke: None,
            stroke_w: Px::<StoredBoard>::ZERO,
            ..ElementStyle::default()
        };
        let slot = self.push(
            ElementKind::Chart,
            self.rect(&chart.at, origin),
            InitContent::Chart(Box::new(content)),
            Some(style),
        )?;
        self.turn(slot, &chart.at);
        Ok(slot)
    }

    /// Record a picture the board could not decode, and land nothing.
    fn unread(&mut self) -> Option<Pos<ImportElement>> {
        self.batch.report.record(
            ToileConstruct::Deck(DeckConstruct::UnreadPicture),
            Outcome::Dropped,
        );
        None
    }

    /// A connector between the two shapes it holds on to. One with a free
    /// end lands as a line between its two ends.
    fn connector(
        &mut self,
        connector: &Connector,
        origin: Point,
        slots: &[Option<Pos<ImportElement>>],
    ) -> Result<(), ImportError> {
        let end_slot = |end: &ambre_pptx::model::ConnectorEnd| {
            end.attached.and_then(|a| {
                slots
                    .get(a.item.to_usize())
                    .copied()
                    .flatten()
                    .map(|s| (s, a.site))
            })
        };
        if let (Some((from, from_site)), Some((to, to_site))) =
            (end_slot(&connector.start), end_slot(&connector.end))
        {
            self.limits.check_element_count(Count::<Elements>::of(
                self.batch.commands.len() + self.batch.connectors.len(),
            ))?;
            self.batch.connectors.push(ImportConnector {
                from: ImportRef::Slot(from),
                from_anch: anchor(from_site),
                to: ImportRef::Slot(to),
                to_anch: anchor(to_site),
                path_type: match connector.route {
                    Route::Straight => PathType::Straight,
                    Route::Elbow => PathType::Elbow,
                    Route::Curved => PathType::Curved,
                },
                arrows: EndCaps {
                    start: cap(connector.start_cap),
                    end: cap(connector.end_cap),
                },
            });
            return Ok(());
        }
        self.batch
            .report
            .record(ToileConstruct::Connector, Outcome::Approximated);
        let steps = [
            PathSegment::MoveTo(connector.start.at),
            PathSegment::LineTo(connector.end.at),
        ];
        let path = self.path(&steps, origin);
        let Line { colour, width } = connector.line;
        let style = ElementStyle {
            fill: None,
            stroke: Some(colour),
            stroke_w: Px::<StoredBoard>::new(width.get()),
            ..ElementStyle::default()
        };
        let rect = self.limits.clamp_rect(path.bounding_box());
        let _ = self.push(
            ElementKind::Shape(ShapeKind::Path),
            rect,
            InitContent::Path(path),
            Some(style),
        )?;
        Ok(())
    }
}

/// The letters and the looks of a slide text, on the board.
fn board_body(text: &Body) -> Body {
    let mut body = text.clone();
    body.map_runs(|look| {
        look.size = look
            .size
            .and_then(|size| board_size(PrintLength::<Pt>::new(size.points())));
        look.family = look
            .family
            .take()
            .map(|face| ambre_core::FontFamily::from_label(face.label()));
    });
    body
}

/// The size a text of a slide draws at on the board. One slide point is one
/// world unit, and the board draws a size at its document pixels: the text
/// keeps its share of the slide.
fn board_size(size: PrintLength<Pt>) -> Option<FontSize> {
    FontSize::from_px(ambre_core::Px::<ambre_core::Doc>::new(size.get()))
}

/// Write the ink, the face, the size, the emphasis, the alignment and the
/// place of `text` into `style`, as an element of `host` draws them. A side
/// and a place `host` has by itself stay unset.
fn text_style(text: &TextBody, host: TextHost, style: &mut ElementStyle) {
    let (align, place) = host.seat();
    style.align = Some(text.align).filter(|own| *own != align);
    style.place = Some(text.anchor).filter(|own| *own != place);
    style.text_color = Some(text.colour);
    let font = &mut style.font;
    if !text.typeface.is_empty() {
        font.family = Some(ambre_core::FontFamily::from_label(&text.typeface));
    }
    font.size = board_size(text.size)
        .and_then(FontSizeChoice::fixed)
        .unwrap_or(FontSizeChoice::DEFAULT);
    font.weight = match text.weight {
        ambre_core::Weight::Bold => ambre_core::Bounded::<ambre_core::FontWeight>::BOLD,
        ambre_core::Weight::Regular => ambre_core::Bounded::<ambre_core::FontWeight>::REGULAR,
    };
    font.italic = text.slant;
    font.underline = text.underline;
    font.strikethrough = text.strikethrough;
}

/// The world point of a slide point, on the slide whose corner is `origin`.
fn point(p: SlidePoint, origin: Point) -> Point {
    Point::new(
        origin.x + f64::from(p.x.get()),
        origin.y + f64::from(p.y.get()),
    )
}

/// The anchor of the board at the site of a box a connector holds on.
const fn anchor(site: Site) -> Anchor {
    match site {
        Site::Top => Anchor::Top,
        Site::Left => Anchor::Left,
        Site::Bottom => Anchor::Bottom,
        Site::Right => Anchor::Right,
    }
}

/// The end of a board connector a file's end draws.
const fn cap(cap: Cap) -> EndCap {
    match cap {
        Cap::Plain => EndCap::Plain,
        Cap::Arrow => EndCap::Arrow,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "deck_import_tests.rs"]
mod tests;
