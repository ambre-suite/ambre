//! The whole PDF of a recorded [`PrintDocument`]: each page's ops replayed on
//! a [`KrillaSurface`].
//!
//! The replay is the converter module's half of the PDF export
//! (`ambre-spec-architecture.md section 2`, the converter module). The Logic
//! thread records the pages through `ambre_draw::list::ListRecorder`, and this
//! function writes them. A page drawn live on a [`KrillaSurface`] and the same
//! page recorded then replayed reach krilla through the same calls.

use ambre_client_core::FileBytes;
use ambre_core::Payload;
use ambre_core::index::{Len, Pos};
use ambre_draw::list::{
    DrawOp, PrintDocument, PrintLink, PrintMeta, PrintPage, PrintTarget, PrintedPages, color_of,
};
use ambre_draw::{DrawSurface, EncodedImage, ImageKey, ImageSource};
use krilla::Data;
use krilla::action::{Action, LinkAction};
use krilla::annotation::{Annotation, LinkAnnotation, Target};
use krilla::destination::XyzDestination;
use krilla::geom::{Point, Rect as KRect};
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::text::Font;

use crate::KrillaSurface;

/// Why a recorded document wrote no PDF.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PdfWriteError {
    /// The document holds no page.
    #[error("no pages to export")]
    Empty,
    /// krilla refused to assemble the bytes.
    #[error("failed to serialize the PDF: {0}")]
    Serialize(String),
}

/// Write `document` to PDF bytes, one page per op list.
///
/// An op that names a face or an image past its table draws nothing. A face
/// krilla cannot read draws nothing on the live surface either. The clip and
/// transform stacks stay balanced whatever the ops: the replay closes what a
/// page left open.
///
/// Each link becomes an annotation of its page. Three links write nothing:
/// one on a page past the last, one that leads there, and one with no area.
/// krilla panics on a place past the last page. The metadata writes
/// the title and the language the document names, and nothing else
/// (`ambre-spec-pdf-export.md section 3`).
///
/// # Errors
///
/// [`PdfWriteError::Empty`] for a document with no page, and
/// [`PdfWriteError::Serialize`] when krilla refuses the bytes.
pub fn write_document(document: &PrintDocument) -> Result<Payload<FileBytes>, PdfWriteError> {
    if document.page.is_none() || document.pages.is_empty() {
        return Err(PdfWriteError::Empty);
    }
    // One krilla font per face, built once: krilla subsets each font once
    // per document, whatever the run count.
    let fonts: Vec<Option<Font>> = document
        .faces
        .iter()
        .map(|face| Font::new(Data::from(face.bytes.as_bytes().to_vec()), face.index.get()))
        .collect();
    let mut pdf = krilla::Document::new();
    if let Some(metadata) = metadata_of(&document.meta) {
        pdf.set_metadata(metadata);
    }
    let count = Len::<PrintedPages>::of(document.pages.len());
    for (index, ops) in document.pages.iter().enumerate() {
        let here = Pos::<PrintedPages>::from_usize(index);
        let mut page = pdf.start_page_with(settings_of(document.size_of(here)));
        {
            let mut surface = page.surface();
            let mut s = KrillaSurface::new(&mut surface);
            replay(&mut s, document, &fonts, ops);
        }
        for link in document.links.iter().filter(|link| link.page == here) {
            if let Some(annotation) = annotation_of(link, count) {
                page.add_annotation(annotation);
            }
        }
        page.finish();
    }
    pdf.finish()
        .map(Payload::<FileBytes>::new)
        .map_err(|e| PdfWriteError::Serialize(format!("{e:?}")))
}

/// The settings of a page of `size`. A size krilla refuses is a point across.
fn settings_of(size: Option<PrintPage>) -> PageSettings {
    size.and_then(|size| PageSettings::from_wh(size.width.get(), size.height.get()))
        .or_else(|| PageSettings::from_wh(1.0, 1.0))
        .unwrap_or_default()
}

/// The metadata `meta` names, or `None` when it names nothing. krilla then
/// writes no information dictionary and no XMP stream.
fn metadata_of(meta: &PrintMeta) -> Option<Metadata> {
    let title = meta.title.clone().filter(|title| !title.is_empty());
    let language = meta.language.as_str().map(str::to_owned);
    if title.is_none() && language.is_none() {
        return None;
    }
    let metadata = Metadata::new();
    let metadata = match title {
        Some(title) => metadata.title(title),
        None => metadata,
    };
    Some(match language {
        Some(language) => metadata.language(language),
        None => metadata,
    })
}

/// The annotation of `link` in a file of `count` pages, or `None` when it
/// has no area or leads past the last page.
fn annotation_of(link: &PrintLink, count: Len<PrintedPages>) -> Option<Annotation> {
    let area = link.area;
    if area.width() <= 0.0 || area.height() <= 0.0 {
        return None;
    }
    // krilla takes the rectangle as `f32`.
    let rect = KRect::from_ltrb(
        area.x0 as f32,
        area.y0 as f32,
        area.x1 as f32,
        area.y1 as f32,
    )?;
    let target = match &link.target {
        PrintTarget::Address(url) => {
            Target::Action(Action::Link(LinkAction::new(url.as_str().to_owned())))
        }
        PrintTarget::Place { page, y } => {
            if *page >= count.as_end() {
                return None;
            }
            let point = Point::from_xy(0.0, y.get());
            Target::Destination(XyzDestination::new(page.to_usize(), point).into())
        }
    };
    Some(LinkAnnotation::new(rect, target).into())
}

/// Replay one page's ops, then pop whatever the page left pushed.
fn replay(
    s: &mut KrillaSurface<'_, '_>,
    document: &PrintDocument,
    fonts: &[Option<Font>],
    ops: &[DrawOp],
) {
    // Each push the replay forwarded, so an unbalanced list cannot pop the
    // page's own state.
    let mut depth = 0usize;
    for op in ops {
        match op {
            DrawOp::FillRect { rect, color } => s.fill_rect(*rect, color_of(*color)),
            DrawOp::StrokeRect { rect, color, width } => {
                s.stroke_rect(*rect, color_of(*color), *width)
            }
            DrawOp::StrokeLine { line, color, width } => {
                s.stroke_line(*line, color_of(*color), *width)
            }
            DrawOp::Glyphs {
                face,
                size,
                glyphs,
                text,
                color,
                transform,
            } => {
                if let Some(Some(font)) = fonts.get(face.to_usize()) {
                    s.draw_glyph_list(
                        font.clone(),
                        *size,
                        glyphs,
                        text,
                        color_of(*color),
                        *transform,
                    );
                }
            }
            DrawOp::PushClip(rect) => {
                depth += 1;
                s.push_clip(*rect);
            }
            DrawOp::PushTransform(transform) => {
                depth += 1;
                s.push_transform(*transform);
            }
            // Both stacks share krilla's one push stack, so either pop closes
            // the last push.
            DrawOp::PopClip | DrawOp::PopTransform => {
                if depth > 0 {
                    depth -= 1;
                    s.pop_clip();
                }
            }
            DrawOp::FillPath { path, color } => s.fill_path(path, &color_of(*color).into()),
            DrawOp::StrokePath {
                path,
                color,
                stroke,
            } => {
                s.stroke_path(path, &color_of(*color).into(), stroke);
            }
            DrawOp::EncodedImage { image, dest } => {
                if let Some(picture) = document.encoded_image(*image) {
                    let source = EncodedImage {
                        key: ImageKey::new(u64::from(image.get())),
                        format: picture.format,
                        bytes: &picture.bytes,
                        size: picture.size,
                    };
                    s.draw_encoded_image(&source, *dest);
                }
            }
            DrawOp::Image { image, dest } => {
                if let Some(picture) = document.image(*image) {
                    let source = ImageSource {
                        key: ImageKey::new(u64::from(image.get())),
                        pixels: &picture.pixels,
                        size: picture.size,
                    };
                    s.draw_image(&source, *dest);
                }
            }
        }
    }
    for _ in 0..depth {
        s.pop_clip();
    }
}

/// The tests of the document writer.
#[cfg(test)]
#[path = "document_tests.rs"]
mod tests;
