//! Board -> file, the outbound half of `toile-import-export`.
//!
//! The SVG serializer is a pure function over a slice of
//! [`ExportElement`](crate::logic::interop::ExportElement). Nothing built that
//! slice from a live board, so no user could export anything. This is that
//! reader: it walks the paint order, projects each element to the export shape,
//! and hands the bytes back as one display event.
//!
//! Read-only by construction (`TOILE-IO-024`): every access here is a `get`, and
//! the outcome carries no CRDT update.

use crate::logic::command::{ToileEvent, ToileOutcome};
use crate::logic::document::chart::ChartRecord;
use crate::logic::document::values::{ElementKind, NodeId, ShapeKind};
use crate::logic::interop::{
    ChartDrawing, ChartOnFile, ExportElement, SvgExport, export_svg, showcase_page,
};
use crate::message::{ToileConstruct, ToileReport};
use ambre_bus::interop::{
    Direction, ExportedFile, FileFormat, InteropAnswer, InteropError, Occurrences, Outcome,
};
use ambre_core::id::{Element, Id};
use ambre_core::{Count, StopCause};
use ambre_draw::FontContext;

use super::ToileState;
use super::codec::{body_of, drawn_path, kind_of, rotation_of, str_of};
use super::names::{ElementKey, FieldValues, MediaKey, Root};
use ambre_core::crdt::CrdtName as _;

/// The stem of the name an SVG export and a showcase page carry. The board's
/// own title is a launcher concern: the Logic thread holds a document, not its
/// listing entry. The name therefore says what the file holds.
const BOARD_STEM: &str = "board";

impl ToileState {
    /// Decode the thumbnail stored for one media address, if the document
    /// carries one and it parses (`toile-media`).
    ///
    /// The thumbnail is every pixel this thread holds. The full blob is
    /// ciphertext on the relay, and no path here fetches it. Both the screen and
    /// an exported page therefore get this resolution (`TOILE-IO-100`).
    ///
    /// A thumbnail larger than the thumbnail edge decodes nothing: its header
    /// is read before any pixel (`TOILE-307`).
    pub(super) fn decoded_thumbnail(
        &self,
        hash: &ambre_core::Validated<ambre_core::ContentHash>,
    ) -> Option<crate::ui::render::DecodedImage> {
        crate::logic::interop::decode_thumbnail(&self.thumbnail_png(hash)?)
    }

    /// The PNG bytes stored as one media address's thumbnail, if the document
    /// carries one (`toile-media`). The entry of that address alone is read.
    /// A read of the whole media map per picture made an export quadratic in
    /// its pictures (audit `W469`).
    fn thumbnail_png(
        &self,
        hash: &ambre_core::Validated<ambre_core::ContentHash>,
    ) -> Option<ambre_core::Payload<ambre_core::ThumbnailPng>> {
        let loro::ValueOrContainer::Container(loro::Container::Map(entry)) =
            self.doc.get_map(Root::Media.as_str()).get(hash.as_str())?
        else {
            return None;
        };
        let loro::LoroValue::Map(fields) = entry.get_value() else {
            return None;
        };
        let loro::LoroValue::Binary(thumb) =
            FieldValues::<MediaKey>::new(&fields).get(MediaKey::Thumb)?
        else {
            return None;
        };
        Some(ambre_core::Payload::<ambre_core::ThumbnailPng>::new(
            thumb.to_vec(),
        ))
    }

    /// The thumbnail an export writes for one media address: the pixels the
    /// board decoded, encoded again (`TOILE-IO-205`, audit `W469`). A peer
    /// writes the stored bytes, and the board shows a placeholder for bytes
    /// that do not decode. So bytes the board never showed never leave in a
    /// file, and no trailing byte rides along.
    fn export_thumbnail(
        &self,
        hash: &ambre_core::Validated<ambre_core::ContentHash>,
    ) -> Option<ambre_core::Payload<ambre_core::ThumbnailPng>> {
        crate::logic::interop::clean_thumbnail(&self.thumbnail_png(hash)?)
    }

    /// Serialize the board to an SVG document (`TOILE-IO-021`). Emits one
    /// [`InteropAnswer::ExportReady`] carrying the bytes, which
    /// the UI thread hands to the browser (`TOILE-IO-085`).
    ///
    /// An empty board still exports: a valid, empty SVG is an answer, and
    /// refusing one would leave the user wondering whether the gesture arrived.
    ///
    /// `font_cx` holds the base faces, which the Logic thread keeps beside the
    /// documents. A chart draws its letters with them, so a board that holds
    /// one answers a refusal without them.
    pub fn export_svg_document(&self, font_cx: Option<&mut FontContext>) -> ToileOutcome {
        let export = match self.svg_of_board(font_cx) {
            Ok(export) => export,
            Err(cause) => {
                return Self::interop_failed(Direction::Export, InteropError::Stopped(cause));
            }
        };
        ToileOutcome::display_only(vec![ToileEvent::Interop(InteropAnswer::ExportReady {
            file: ExportedFile {
                filename: ambre_client_core::ExportFilename::named(
                    BOARD_STEM,
                    ambre_client_core::ExportExtension::Svg,
                ),
                media_type: ambre_core::MediaType::from("image/svg+xml"),
                data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(
                    export.document.into_bytes(),
                ),
            },
            // What no SVG shape expresses, named rather than dropped in
            // silence (`TOILE-IO-025`).
            report: export.report,
        })])
    }

    /// Write the board as a showcase page (`TOILE-IO-138`): the SVG export
    /// inline, and no board state beside it (`TOILE-IO-018`).
    ///
    /// The answer is a display event alone. The page reaches the UI thread's
    /// download path and no other, so neither the Sync worker nor the relay
    /// ever holds it (`ZK-037`).
    ///
    /// `font_cx` is that of [`export_svg_document`](Self::export_svg_document).
    pub fn export_showcase_document(&self, font_cx: Option<&mut FontContext>) -> ToileOutcome {
        let svg = match self.svg_of_board(font_cx) {
            Ok(svg) => svg,
            Err(cause) => {
                return Self::interop_failed(Direction::Export, InteropError::Stopped(cause));
            }
        };
        let data = showcase_page(&svg);
        // The page draws what the SVG export draws, so it drops what that
        // export drops, and says so under its own format (`TOILE-IO-139`).
        let mut report = ToileReport::new(Direction::Export, FileFormat::Html);
        report.absorb(svg.report);
        ToileOutcome::display_only(vec![ToileEvent::Interop(InteropAnswer::ExportReady {
            file: ExportedFile {
                filename: ambre_client_core::ExportFilename::named(
                    BOARD_STEM,
                    ambre_client_core::ExportExtension::Html,
                ),
                media_type: ambre_core::MediaType::from("text/html"),
                data,
            },
            report,
        })])
    }

    /// The SVG export of the board, connectors named in its report.
    fn svg_of_board(&self, font_cx: Option<&mut FontContext>) -> Result<SvgExport, StopCause> {
        let mut export = export_svg(&self.export_elements(font_cx)?);
        // A connector never reaches the serializer, so the board walk names
        // each one itself rather than lose it in silence (`TOILE-IO-025`).
        let connectors = self
            .layer_order()
            .iter()
            .filter(|node| matches!(node, NodeId::Connector(_)))
            .count();
        export.report.record_count(
            ToileConstruct::Connector,
            Outcome::Dropped,
            Count::<Occurrences>::of(connectors),
        );
        Ok(export)
    }

    /// Every element of the board, in paint order, as the serializer's shape.
    ///
    /// * Connectors are not elements, so they do not appear here. The caller
    ///   reports them (`TOILE-IO-025`).
    /// * A group carries no geometry of its own, and the serializer skips it.
    ///   Its members therefore export flat.
    fn export_elements(
        &self,
        mut font_cx: Option<&mut FontContext>,
    ) -> Result<Vec<ExportElement>, StopCause> {
        let mut elements = Vec::new();
        for node in self.layer_order().iter() {
            let NodeId::Element(id) = node else {
                continue;
            };
            let Some(mut element) = self.export_element(id) else {
                continue;
            };
            if element.kind == ElementKind::Chart {
                let fonts = font_cx.as_deref_mut().ok_or(StopCause::FontsLoading)?;
                element.drawing = self.chart_page(id, fonts).map(ChartDrawing::from);
            }
            elements.push(element);
        }
        Ok(elements)
    }

    /// One element, read from the CRDT exactly as the display pass reads it.
    /// That means the stored box for anything with geometry, and the derived
    /// union for a group.
    pub(super) fn export_element(&self, id: &Id<Element>) -> Option<ExportElement> {
        let em = self.element_map(id)?;
        let kind = kind_of(&em);
        let rect = if kind == ElementKind::Group {
            self.bounds.get(id).copied()?
        } else {
            self.drawn_box(id, &em)
        };
        Some(ExportElement {
            kind,
            rect,
            rotation: rotation_of(&em),
            style: self.style_read(&em),
            path: match kind {
                ElementKind::Shape(ShapeKind::Path) => drawn_path(&em, rect),
                _ => None,
            },
            // A body the map lacks exports as an empty one. A shape's label
            // is its body (`TOILE-309`).
            text: kind
                .carries_body()
                .then(|| body_of(&em).unwrap_or_default()),
            media_hash: match kind {
                ElementKind::Image => str_of(&em, ElementKey::Hash).and_then(|hash| {
                    ambre_core::Validated::<ambre_core::ContentHash>::parse(&hash).ok()
                }),
                _ => None,
            },
            // The plaintext thumbnail, re-encoded as the PNG the export writes
            // inline (`TOILE-IO-087`): the pixels the board decoded, never the
            // stored bytes (`TOILE-IO-205`).
            image_png: match kind {
                ElementKind::Image => str_of(&em, ElementKey::Hash)
                    .and_then(|hash| {
                        ambre_core::Validated::<ambre_core::ContentHash>::parse(&hash).ok()
                    })
                    .and_then(|hash| self.export_thumbnail(&hash)),
                _ => None,
            },
            chart: (kind == ElementKind::Chart)
                .then(|| Box::new(ChartOnFile::of(&ChartRecord::read(&em)))),
            drawing: None,
        })
    }
}

/// The deck as a PDF (`toile-pdf-export`), one page per slide.
///
/// Gated behind the `pdf` feature, and served by the Logic thread rather than by
/// the board alone. The render walk needs the base font faces the Main thread
/// fetched at boot. Those faces live beside the documents and not inside one.
#[cfg(feature = "pdf")]
impl ToileState {
    /// Render the deck at `page` size, or say why there is nothing to render.
    /// Read-only: the walk takes the board by shared reference and the outcome
    /// carries no update (`TOILE-IO-046`). Every page is recorded in one call:
    /// the Logic thread records them over several passes through
    /// [`record_deck`](Self::record_deck) instead.
    ///
    /// # Errors
    ///
    /// [`PdfExportError::Empty`] when the board yields no page, and
    /// [`PdfExportError::Convert`] when the converter refuses or cannot run.
    ///
    /// [`PdfExportError::Empty`]: crate::logic::interop::PdfExportError::Empty
    /// [`PdfExportError::Convert`]: crate::logic::interop::PdfExportError::Convert
    pub fn export_pdf_document(
        &self,
        page: crate::logic::interop::PageSize,
        font_cx: &mut ambre_draw::FontContext,
        converter: &ambre_convert::Converter,
    ) -> Result<
        ambre_core::Payload<ambre_client_core::FileBytes>,
        crate::logic::interop::PdfExportError,
    > {
        let mut recording = self.record_deck(page)?;
        while !recording.is_recorded() {
            recording.record_next(self, font_cx);
        }
        crate::logic::interop::write_pdf(recording.into_document(), converter)
    }

    /// Start a deck export at `page` size, with no page recorded yet
    /// (`TOILE-IO-099`). It reads the slides, the pictures and the version of
    /// the board now, and derives no page. Each step frames and derives one
    /// page from the board at that version, so an edit after this call
    /// reaches no page (`TOILE-IO-133`).
    ///
    /// The recording holds the `media` map's inline thumbnails. The caller then
    /// asks for the stored files through
    /// [`DeckRecording::fetch_full`](crate::logic::interop::DeckRecording::fetch_full),
    /// so a page draws each picture at the resolution it was stored at
    /// (`TOILE-IO-100`). A thumbnail is the fallback when a file did not open.
    ///
    /// # Errors
    ///
    /// [`PdfExportError::Empty`](crate::logic::interop::PdfExportError::Empty)
    /// when the board yields no page.
    pub fn record_deck(
        &self,
        page: crate::logic::interop::PageSize,
    ) -> Result<crate::logic::interop::DeckRecording, crate::logic::interop::PdfExportError> {
        // The page camera maps world units onto PDF points 1:1, so the text
        // cache of the recording runs at unit scale like the export walk.
        crate::logic::interop::DeckRecording::new(
            self.deck_pages(page),
            self,
            page,
            ambre_canvas::Theme::Light.palette(),
            self.media_thumbnails(),
        )
    }

    /// Record the PNG export of `scope`: its one page, through the screen's
    /// walk, in one step (`toile-import-export`). The converter thread
    /// rasterizes the request, so this call draws no pixel (`TOILE-IO-017`).
    /// `font_cx` carries the base faces, as for the deck's PDF export.
    ///
    /// # Errors
    ///
    /// The [`PngExportError`] of [`png_page`](Self::png_page).
    ///
    /// [`PngExportError`]: crate::logic::interop::PngExportError
    #[cfg(feature = "pdf")]
    pub fn record_png(
        &self,
        scope: &crate::message::PngScope,
        font_cx: &mut ambre_draw::FontContext,
    ) -> Result<crate::logic::interop::PngRequest, crate::logic::interop::PngExportError> {
        let light = crate::message::PageTheme::Light;
        self.record_png_within(scope, ambre_convert::RASTER_EDGE, light, font_cx)
    }

    /// Record the picture of the slide `frame` at `size` (`TOILE-UI-495`):
    /// the frame's PNG export, its longest edge at the edge of `size`. It
    /// paints with the palette of `theme`, so a picture matches the page.
    ///
    /// # Errors
    ///
    /// [`PngExportError::NoFrame`] for an id that names no frame.
    ///
    /// [`PngExportError::NoFrame`]: crate::logic::interop::PngExportError::NoFrame
    #[cfg(feature = "pdf")]
    pub fn record_slide_png(
        &self,
        frame: &Id<ambre_core::id::Frame>,
        size: crate::message::SlidePictureSize,
        theme: crate::message::PageTheme,
        font_cx: &mut ambre_draw::FontContext,
    ) -> Result<crate::logic::interop::PngRequest, crate::logic::interop::PngExportError> {
        let scope = crate::message::PngScope::Frame(frame.clone().into());
        self.record_png_within(&scope, size.edge(), theme, font_cx)
    }

    /// The recording of [`record_png`](Self::record_png), its longest edge
    /// at most `edge` pixels, painted with the palette of `theme`.
    #[cfg(feature = "pdf")]
    fn record_png_within(
        &self,
        scope: &crate::message::PngScope,
        edge: ambre_core::Px<ambre_core::Image>,
        theme: crate::message::PageTheme,
        font_cx: &mut ambre_draw::FontContext,
    ) -> Result<crate::logic::interop::PngRequest, crate::logic::interop::PngExportError> {
        let png = self.png_page_within(scope, edge)?;
        let mut recording = crate::logic::interop::DeckRecording::new(
            crate::logic::interop::DeckPages::Planned(vec![png.plan]),
            self,
            png.points,
            match theme {
                crate::message::PageTheme::Dark => ambre_canvas::Theme::Dark,
                crate::message::PageTheme::Light => ambre_canvas::Theme::Light,
            }
            .palette(),
            self.media_thumbnails(),
        )
        .map_err(|_| crate::logic::interop::PngExportError::Empty)?;
        recording.record_next(self, font_cx);
        Ok(crate::logic::interop::PngRequest {
            document: recording.into_document(),
            size: png.size,
        })
    }

    /// Every picture the board can draw, keyed by content hash: each media
    /// entry's inline thumbnail, decoded to pixels. An entry whose bytes do not
    /// decode is left out, so its element paints the placeholder box rather than
    /// failing the export. The tests read the pixels through it; an export
    /// decodes each picture in the step of its page instead.
    #[cfg(test)]
    pub(super) fn decoded_media(
        &self,
    ) -> ambre_core::hash::HashMap<
        ambre_core::Validated<ambre_core::ContentHash>,
        crate::ui::render::DecodedImage,
    > {
        self.media_thumbnails()
            .into_iter()
            .filter_map(|(hash, thumb)| {
                crate::logic::interop::decode_thumbnail(&thumb).map(|image| (hash, image))
            })
            .collect()
    }

    /// Every picture the board can draw, keyed by content hash: each media
    /// entry's inline thumbnail, still encoded. A key that spells no address
    /// is left out.
    fn media_thumbnails(&self) -> crate::logic::interop::Thumbnails {
        let mut out = crate::logic::interop::Thumbnails::default();
        let loro::LoroValue::Map(entries) = self.doc.get_map(Root::Media.as_str()).get_deep_value()
        else {
            return out;
        };
        for (hash, entry) in entries.iter() {
            // A peer wrote the key, so a text that spells no address is left
            // out like bytes that do not decode.
            let Some(hash) = ambre_core::Validated::<ambre_core::ContentHash>::parse(hash).ok()
            else {
                continue;
            };
            let loro::LoroValue::Map(fields) = entry else {
                continue;
            };
            let Some(loro::LoroValue::Binary(thumb)) =
                FieldValues::<MediaKey>::new(fields).get(MediaKey::Thumb)
            else {
                continue;
            };
            out.insert(
                hash,
                ambre_core::Payload::<ambre_core::ThumbnailPng>::new(thumb.to_vec()),
            );
        }
        out
    }
}

impl ToileState {
    /// The page a PNG export of `scope` rasterizes (`toile-import-export`).
    /// It shows the whole board with a margin, unclipped. Or it shows one
    /// frame clipped to its rect, as a page of the deck is (`TOILE-IO-030`).
    /// Read-only, like
    /// [`pdf_pages`](Self::pdf_pages).
    ///
    /// # Errors
    ///
    /// [`PngExportError::Empty`] for a board with no element, and
    /// [`PngExportError::NoFrame`] for an id that names no frame.
    ///
    /// [`PngExportError::Empty`]: crate::logic::interop::PngExportError::Empty
    /// [`PngExportError::NoFrame`]: crate::logic::interop::PngExportError::NoFrame
    #[cfg(feature = "pdf")]
    pub fn png_page(
        &self,
        scope: &crate::message::PngScope,
    ) -> Result<crate::logic::interop::PngPage, crate::logic::interop::PngExportError> {
        self.png_page_within(scope, ambre_convert::RASTER_EDGE)
    }

    /// The page of [`png_page`](Self::png_page), its longest edge at most
    /// `edge` pixels: a picture of a slide asks for less than an export.
    #[cfg(feature = "pdf")]
    pub(super) fn png_page_within(
        &self,
        scope: &crate::message::PngScope,
        edge: ambre_core::Px<ambre_core::Image>,
    ) -> Result<crate::logic::interop::PngPage, crate::logic::interop::PngExportError> {
        use crate::logic::interop::{PngExportError, board_region, png_page};
        let (region, clip) = match scope {
            crate::message::PngScope::Board => {
                let content = self.content_bounds().ok_or(PngExportError::Empty)?;
                (board_region(content), None)
            }
            crate::message::PngScope::Frame(id) => {
                if !self.is_frame(id) {
                    return Err(PngExportError::NoFrame);
                }
                let rect = self.element_rect(id).ok_or(PngExportError::NoFrame)?;
                (rect, Some(rect))
            }
        };
        let empty = match scope {
            crate::message::PngScope::Board => PngExportError::Empty,
            crate::message::PngScope::Frame(_) => PngExportError::NoFrame,
        };
        png_page(region, clip, edge).ok_or(empty)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "export_media_request_tests.rs"]
mod media_request_tests;

/// The showcase bundle (`toile-import-export` section 1.7).
#[cfg(test)]
#[path = "export_showcase_tests.rs"]
mod showcase_tests;
