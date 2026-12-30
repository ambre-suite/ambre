//! A recorded draw list: the [`DrawSurface`] calls of a page, as data.
//!
//! The PDF writer lives in the converter module, a second wasm instance the
//! Logic thread loads on the first conversion (`ambre-spec-architecture.md
//! section 2`, the converter module). That instance shares no memory with the
//! Logic thread, so a page cannot cross as borrowed glyph runs and pixels. The
//! [`ListRecorder`] turns each call into a [`DrawOp`] that owns its data, and
//! the writer replays the ops on its own surface.
//!
//! A glyph run keeps its shaped glyphs and an index into the face table of
//! the [`PrintDocument`]. Each face thus crosses once, whatever the run count.
//! An image keeps an index into the image table for the same reason.
//!
//! Only a solid brush records. The PDF surface draws nothing for a gradient
//! today, so the list drops what the writer would drop.

use std::collections::HashMap;

use ambre_core::index::{Axis, Len, Pos};
use ambre_core::{FontBytes, Payload, PrintLength, Pt, Px, Rgba, RgbaPixels, Surface};
use kurbo::{Affine, BezPath, Line, Rect, Stroke};
use peniko::{Brush, Color};
use serde::{Deserialize, Serialize};

use crate::cluster::{GlyphCluster, SliceText, mapped_glyphs, relative, slice_text};
use crate::{
    DrawSurface, EncodedFormat, EncodedImage, GlyphRun, ImageKey, ImageSource, ParleyBrush,
};

/// The faces of a [`PrintDocument`], counted from zero.
#[derive(Debug, PartialEq, Eq)]
pub enum Faces {}

impl Axis for Faces {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Face");
}

/// The images of a [`PrintDocument`], counted from zero.
#[derive(Debug, PartialEq, Eq)]
pub enum Pictures {}

impl Axis for Pictures {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Picture");
}

/// One font file and the face inside it, as the shaper read it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrintFace {
    /// The whole font file.
    pub bytes: Payload<FontBytes>,
    /// The face inside a collection file, zero for a single-face file.
    pub index: Pos<FaceInFile>,
}

impl PrintFace {
    /// Whether the face draws bold letters. Bytes no reader opens draw none.
    #[must_use]
    pub fn weight(&self) -> ambre_core::Weight {
        use parley::fontique::{FontInfo, FontWeight, SourceId, SourceInfo, SourceKind};
        let bytes = peniko::Blob::from(self.bytes.as_bytes().to_vec());
        let source = SourceInfo::new(SourceId::new(), SourceKind::Memory(bytes));
        let info = FontInfo::from_source(source, self.index.get());
        if info.is_some_and(|info| info.weight() >= FontWeight::SEMI_BOLD) {
            ambre_core::Weight::Bold
        } else {
            ambre_core::Weight::Regular
        }
    }
}

/// The faces inside one font collection file, counted from zero.
#[derive(Debug, PartialEq, Eq)]
pub enum FaceInFile {}

impl Axis for FaceInFile {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FaceInFile");
}

/// Decoded pixels an image op paints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrintImage {
    /// Non-premultiplied RGBA8 samples, row-major, `width * height * 4` bytes.
    pub pixels: Payload<RgbaPixels>,
    /// The native pixel size of the image.
    pub size: ambre_core::Size<Px<ambre_core::Image>>,
}

/// The encoded pictures of a [`PrintDocument`], counted from zero.
#[derive(Debug, PartialEq, Eq)]
pub enum EncodedPictures {}

impl Axis for EncodedPictures {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EncodedPicture");
}

/// A picture in its file's encoding, which the writer embeds at full
/// resolution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrintEncodedImage {
    pub format: EncodedFormat,
    /// The whole file, as stored.
    pub bytes: Payload<ambre_core::MediaBytes>,
    /// The pixel size its header declares.
    pub size: ambre_core::Size<Px<ambre_core::Image>>,
}

/// One shaped glyph of a run, at the run's font size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PrintGlyph {
    /// The glyph id inside its face.
    pub id: Pos<Glyphs>,
    /// How far the pen moves after the glyph.
    pub advance: Px<Surface>,
    /// The glyph's offset from the pen, along the line.
    pub x: Px<Surface>,
    /// The glyph's position from the baseline, downward.
    pub y: Px<Surface>,
    /// The bytes of the run's text that the glyph draws (`PDF-005`).
    pub cluster: GlyphCluster,
}

/// The glyph ids inside one face, as the font numbers them.
#[derive(Debug, PartialEq, Eq)]
pub enum Glyphs {}

impl Axis for Glyphs {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Glyph");
}

/// One recorded [`DrawSurface`] call. Each variant owns what its call borrowed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DrawOp {
    /// [`DrawSurface::fill_rect`].
    FillRect { rect: Rect, color: Rgba },
    /// [`DrawSurface::stroke_rect`].
    StrokeRect {
        rect: Rect,
        color: Rgba,
        width: Px<Surface>,
    },
    /// [`DrawSurface::stroke_line`].
    StrokeLine {
        line: Line,
        color: Rgba,
        width: Px<Surface>,
    },
    /// [`DrawSurface::draw_glyphs`], with a solid brush.
    Glyphs {
        face: Pos<Faces>,
        size: Px<Surface>,
        glyphs: Vec<PrintGlyph>,
        /// The text the glyphs draw, which each glyph's cluster cuts.
        text: String,
        color: Rgba,
        transform: Affine,
    },
    /// [`DrawSurface::push_clip`].
    PushClip(Rect),
    /// [`DrawSurface::pop_clip`].
    PopClip,
    /// [`DrawSurface::fill_path`], with a solid brush.
    FillPath { path: BezPath, color: Rgba },
    /// [`DrawSurface::stroke_path`], with a solid brush.
    StrokePath {
        path: BezPath,
        color: Rgba,
        stroke: Stroke,
    },
    /// [`DrawSurface::draw_image`].
    Image { image: Pos<Pictures>, dest: Rect },
    /// [`DrawSurface::draw_encoded_image`].
    EncodedImage {
        image: Pos<EncodedPictures>,
        dest: Rect,
    },
    /// [`DrawSurface::push_transform`].
    PushTransform(Affine),
    /// [`DrawSurface::pop_transform`].
    PopTransform,
}

/// A page size, in PDF points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PrintPage {
    pub width: PrintLength<Pt>,
    pub height: PrintLength<Pt>,
}

/// The pages of a [`PrintDocument`], counted from zero.
#[derive(Debug, PartialEq, Eq)]
pub enum PrintedPages {}

impl Axis for PrintedPages {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PrintedPage");
}

/// Where a link of a page leads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PrintTarget {
    /// An address outside the file. The caller hands only an address a
    /// reader may open.
    Address(ambre_core::LinkUrl),
    /// A place inside the file: a page, and a height down it.
    Place {
        page: Pos<PrintedPages>,
        y: PrintLength<Pt>,
    },
}

/// A live link on a page: the area a reader clicks, in the page's points
/// from its top-left corner, and where the link leads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrintLink {
    pub page: Pos<PrintedPages>,
    pub area: Rect,
    pub target: PrintTarget,
}

/// What the file says about itself. A field left empty writes nothing: the
/// writer adds no value of its own (`ambre-spec-pdf-export.md section 3`).
#[derive(Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PrintMeta {
    /// The title, user text.
    pub title: Option<String>,
    /// The language the text is written in, or none.
    pub language: ambre_client_core::DocumentLocale,
}

// The title is user content: a log carries its length alone.
impl std::fmt::Debug for PrintMeta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrintMeta")
            .field("title", &self.title.as_ref().map(ambre_core::Redacted::new))
            .field("language", &self.language)
            .finish()
    }
}

/// A whole document to print: one op list per page, the size of the pages,
/// and the faces and images the ops name by index.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PrintDocument {
    /// The size of the first page, and of each page after it until
    /// [`Self::sizes`] says another. `None` only for a document with no page.
    pub page: Option<PrintPage>,
    /// Each page from which the pages have another size, in the order of the
    /// pages.
    pub sizes: Vec<(Pos<PrintedPages>, PrintPage)>,
    /// The op list of each page, in order.
    pub pages: Vec<Vec<DrawOp>>,
    /// The faces the glyph ops name.
    pub faces: Vec<PrintFace>,
    /// The images the image ops name.
    pub images: Vec<PrintImage>,
    /// The encoded pictures the encoded image ops name.
    pub encoded: Vec<PrintEncodedImage>,
    /// The live links of every page, by the page they sit on.
    pub links: Vec<PrintLink>,
    /// The title and the language the file declares.
    pub meta: PrintMeta,
}

impl PrintDocument {
    /// An empty document whose pages are `page` large.
    pub fn new(page: PrintPage) -> Self {
        Self {
            page: Some(page),
            ..Self::default()
        }
    }

    /// Give the pages from the next one on the size `page`.
    pub fn resize(&mut self, page: PrintPage) {
        let next = Len::<PrintedPages>::of(self.pages.len()).as_end();
        if self.size_of(next) == Some(page) {
            return;
        }
        if self.pages.is_empty() {
            self.page = Some(page);
        } else {
            self.sizes.push((next, page));
        }
    }

    /// The size of `page`. `None` for a document with no page.
    pub fn size_of(&self, page: Pos<PrintedPages>) -> Option<PrintPage> {
        self.sizes
            .iter()
            .rev()
            .find(|(from, _)| *from <= page)
            .map(|(_, size)| *size)
            .or(self.page)
    }

    /// The face an op names, or `None` for an index past the table.
    pub fn face(&self, face: Pos<Faces>) -> Option<&PrintFace> {
        self.faces.get(face.to_usize())
    }

    /// The image an op names, or `None` for an index past the table.
    pub fn image(&self, image: Pos<Pictures>) -> Option<&PrintImage> {
        self.images.get(image.to_usize())
    }

    /// The encoded picture an op names, or `None` for an index past the
    /// table.
    pub fn encoded_image(&self, image: Pos<EncodedPictures>) -> Option<&PrintEncodedImage> {
        self.encoded.get(image.to_usize())
    }
}

/// A [`DrawSurface`] that records one page of a [`PrintDocument`].
///
/// Each face and each image enters the document's table once. The recorder
/// keys a face by the identity of its shared blob, and an image by its
/// [`ImageKey`].
pub struct ListRecorder<'a> {
    document: &'a mut PrintDocument,
    ops: Vec<DrawOp>,
    faces: &'a mut HashMap<FaceKey, Pos<Faces>>,
    images: &'a mut HashMap<ImageKey, Pos<Pictures>>,
    encoded: &'a mut HashMap<ImageKey, Pos<EncodedPictures>>,
}

/// The identity of a face the shaper used: its blob and the face inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FaceKey {
    blob: u64,
    index: Pos<FaceInFile>,
}

/// The tables a run of [`ListRecorder`]s shares across the pages of one
/// document, so a face used on every page enters once.
#[derive(Default)]
pub struct RecorderTables {
    faces: HashMap<FaceKey, Pos<Faces>>,
    images: HashMap<ImageKey, Pos<Pictures>>,
    encoded: HashMap<ImageKey, Pos<EncodedPictures>>,
}

impl<'a> ListRecorder<'a> {
    /// A recorder of one page of `document`, sharing `tables` with the other
    /// pages of the same document.
    pub fn new(document: &'a mut PrintDocument, tables: &'a mut RecorderTables) -> Self {
        Self {
            document,
            ops: Vec::new(),
            faces: &mut tables.faces,
            images: &mut tables.images,
            encoded: &mut tables.encoded,
        }
    }

    /// Close the page: append its ops to the document.
    pub fn finish(self) {
        self.document.pages.push(self.ops);
    }

    fn face_of(&mut self, run: &GlyphRun<'_, ParleyBrush>) -> Pos<Faces> {
        let data = run.run().font();
        let key = FaceKey {
            blob: data.data.id(),
            index: Pos::new(data.index),
        };
        if let Some(face) = self.faces.get(&key) {
            return *face;
        }
        let face = Pos::<Faces>::from_usize(self.document.faces.len());
        self.document.faces.push(PrintFace {
            bytes: Payload::new(data.data.data().to_vec()),
            index: key.index,
        });
        self.faces.insert(key, face);
        face
    }
}

/// The glyphs of `run` with the cluster each one draws, and the text those
/// clusters cut. `source` is the text the run's layout was built from.
///
/// This is the one glyph-to-character mapping of the workspace (`PDF-005`):
/// the recorder and the live PDF surface both call it. A `source` that is
/// not the layout's text yields an empty text and empty clusters, so the
/// glyphs still draw.
pub fn print_glyphs(
    run: &GlyphRun<'_, ParleyBrush>,
    source: crate::LayoutText<'_>,
) -> (Vec<PrintGlyph>, String) {
    let mapped = mapped_glyphs(run);
    let print = |g: &parley::Glyph, cluster: GlyphCluster| PrintGlyph {
        id: Pos::<Glyphs>::new(g.id),
        advance: Px::new(f64::from(g.advance)),
        x: Px::new(f64::from(g.x)),
        y: Px::new(f64::from(g.y)),
        cluster,
    };
    match slice_text(&mapped, source) {
        Some(SliceText { text, low }) => {
            let glyphs = mapped
                .iter()
                .map(|(g, bytes)| print(g, relative(*bytes, low)))
                .collect();
            (glyphs, text)
        }
        // The run draws its shapes alone: `source` is not its layout's text.
        None if mapped.is_empty() => (
            run.glyphs()
                .map(|g| print(&g, GlyphCluster::default()))
                .collect(),
            String::new(),
        ),
        None => (
            mapped
                .iter()
                .map(|(g, _)| print(g, GlyphCluster::default()))
                .collect(),
            String::new(),
        ),
    }
}

/// The packed colour of a peniko colour, each channel rounded to a byte. The
/// PDF surface writes bytes too, so the round trip loses nothing it keeps.
pub fn rgba_of(color: Color) -> Rgba {
    let [r, g, b, a] = color.to_rgba8().to_u8_array();
    Rgba::from_channels(r, g, b, a)
}

/// The peniko colour of a packed colour.
pub fn color_of(rgba: Rgba) -> Color {
    let [r, g, b, a] = rgba.channels();
    Color::from_rgba8(r, g, b, a)
}

/// The colour of a solid brush, `None` for a gradient or an image brush.
fn solid(brush: &Brush) -> Option<Rgba> {
    match brush {
        Brush::Solid(c) => Some(rgba_of(*c)),
        _ => None,
    }
}

impl DrawSurface for ListRecorder<'_> {
    fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.ops.push(DrawOp::FillRect {
            rect,
            color: rgba_of(color),
        });
    }

    fn stroke_rect(&mut self, rect: Rect, color: Color, width: Px<Surface>) {
        self.ops.push(DrawOp::StrokeRect {
            rect,
            color: rgba_of(color),
            width,
        });
    }

    fn stroke_line(&mut self, line: Line, color: Color, width: Px<Surface>) {
        self.ops.push(DrawOp::StrokeLine {
            line,
            color: rgba_of(color),
            width,
        });
    }

    fn draw_glyphs(
        &mut self,
        run: &GlyphRun<'_, ParleyBrush>,
        text: crate::LayoutText<'_>,
        brush: &Brush,
        transform: Affine,
    ) {
        let Some(color) = solid(brush) else {
            return;
        };
        let (glyphs, text) = print_glyphs(run, text);
        if glyphs.is_empty() {
            return;
        }
        let face = self.face_of(run);
        self.ops.push(DrawOp::Glyphs {
            face,
            size: Px::new(f64::from(run.run().font_size())),
            glyphs,
            text,
            color,
            transform,
        });
    }

    fn push_clip(&mut self, rect: Rect) {
        self.ops.push(DrawOp::PushClip(rect));
    }

    fn pop_clip(&mut self) {
        self.ops.push(DrawOp::PopClip);
    }

    fn fill_path(&mut self, path: &BezPath, brush: &Brush) {
        if let Some(color) = solid(brush) {
            self.ops.push(DrawOp::FillPath {
                path: path.clone(),
                color,
            });
        }
    }

    fn stroke_path(&mut self, path: &BezPath, brush: &Brush, stroke: &Stroke) {
        if let Some(color) = solid(brush) {
            self.ops.push(DrawOp::StrokePath {
                path: path.clone(),
                color,
                stroke: stroke.clone(),
            });
        }
    }

    fn draw_image(&mut self, image: &ImageSource<'_>, dest: Rect) {
        let index = match self.images.get(&image.key) {
            Some(index) => *index,
            None => {
                let index = Pos::<Pictures>::from_usize(self.document.images.len());
                self.document.images.push(PrintImage {
                    pixels: image.pixels.clone(),
                    size: image.size,
                });
                self.images.insert(image.key, index);
                index
            }
        };
        self.ops.push(DrawOp::Image { image: index, dest });
    }

    fn draw_encoded_image(&mut self, image: &EncodedImage<'_>, dest: Rect) {
        let index = match self.encoded.get(&image.key) {
            Some(index) => *index,
            None => {
                let index = Pos::<EncodedPictures>::from_usize(self.document.encoded.len());
                self.document.encoded.push(PrintEncodedImage {
                    format: image.format,
                    bytes: image.bytes.clone(),
                    size: image.size,
                });
                self.encoded.insert(image.key, index);
                index
            }
        };
        self.ops.push(DrawOp::EncodedImage { image: index, dest });
    }

    fn push_transform(&mut self, transform: Affine) {
        self.ops.push(DrawOp::PushTransform(transform));
    }

    fn pop_transform(&mut self) {
        self.ops.push(DrawOp::PopTransform);
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
