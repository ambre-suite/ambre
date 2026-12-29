//! A picture's pure rules: its bounds, its size, its decode and the cache of
//! decoded pictures (`features/ambre-spec-prose-images.md section 3`).
//!
//! Nothing here touches the document, the network or a key. The Logic
//! thread holds one [`PictureCache`] per document, asks the Sync worker for
//! the bytes, and hands each decode to the converter thread.

use std::collections::HashMap;
use std::sync::Arc;

use super::values::read_pt;
use ambre_core::{
    ContentHash, Count, Doc, Image, MediaBytes, Octets, Payload, PrintLength, Pt, Px, Seq, Size,
    Validated,
};

use crate::message::{
    AspectLock, DecodedPicture, DisplaySize, MediaFailure, Orientation, PictureShown,
    PrintedPicture,
};

/// The largest edge a source file may declare, each edge apart
/// (`PROSE-FEAT-314`). A decode expands the file before it scales it down,
/// so the header is held to this first (`ambre-spec-budgets.md section 6`).
pub const MAX_SOURCE_EDGE: Px<Image> = Px::new(8192);

/// The largest edge of a decoded picture the cache holds (`PROSE-FEAT-315`).
/// A full-width picture of a printed page is about 300 dots an inch at it.
pub const CACHE_EDGE: Px<Image> = Px::new(2048);

/// The largest display edge the document stores (`PROSE-FEAT-059`). Past it
/// no page can show the picture, and the layout cost is unbounded
/// (`ambre-spec-budgets.md section 6`).
pub const MAX_DISPLAY_EDGE: Px<Doc> = Px::new(4096.0);

/// The decoded bytes the cache of one document holds before it evicts
/// (`PROSE-FEAT-054`, `ambre-spec-budgets.md section 6`).
pub const CACHE_CAP: Count<Octets> = Count::new(64 * 1024 * 1024);

/// Say which decode the images module runs for `bytes`, at most
/// [`CACHE_EDGE`] a side, upright.
///
/// The header is read here and held to [`MAX_SOURCE_EDGE`], so a file that
/// declares a huge size costs its header alone. The module holds the header
/// and its decoder to the same bound, so a header that lies is refused too.
/// The Logic thread never decodes a picture, and never waits for one
/// (`PROSE-FEAT-330`).
///
/// # Errors
///
/// [`MediaFailure::Undecodable`] for a format this build does not decode, or
/// a header past the bound or broken.
///
/// The bytes are taken whole: they move on to the request with no copy.
pub fn decode(bytes: Payload<MediaBytes>) -> Result<ambre_convert::Conversion, MediaFailure> {
    native_size(&bytes)?;
    let raw = stored_size(&bytes).ok_or(MediaFailure::Undecodable)?;
    let bound = Size::new(MAX_SOURCE_EDGE, MAX_SOURCE_EDGE);
    let size = cache_size(raw);
    if ambre_convert::jpeg::is_jpeg(&bytes) {
        return Ok(ambre_convert::Conversion::DecodeJpeg(
            ambre_convert::jpeg::JpegDecode {
                data: bytes.into_role(),
                bound,
                size,
                turn: ambre_convert::jpeg::JpegTurn::Upright,
            },
        ));
    }
    if ambre_convert::raster::is_png(&bytes) {
        return Ok(ambre_convert::Conversion::DecodePng(
            ambre_convert::raster::PngDecode {
                data: bytes.into_role(),
                bound,
                size,
                turn: ambre_convert::jpeg::JpegTurn::Upright,
            },
        ));
    }
    // A GIF shows its first frame: a page holds a still picture.
    Ok(ambre_convert::Conversion::DecodeGif(
        ambre_convert::raster::GifDecode {
            data: bytes.into_role(),
            bound,
            size,
            budget: Count::new(0),
        },
    ))
}

/// The picture the images module answered for a [`decode`]: the pixels of a
/// JPEG or a PNG, or the first frame of a GIF. `None` for an answer of
/// another kind.
#[must_use]
pub fn from_converted(converted: ambre_convert::Converted) -> Option<DecodedPicture> {
    let pixels = match converted {
        ambre_convert::Converted::Pixels(pixels) => pixels,
        ambre_convert::Converted::Frames(frames) => frames.into_first()?,
        _ => return None,
    };
    Some(DecodedPicture {
        pixels: pixels.rgba,
        size: pixels.size,
    })
}

/// [`decode`] carried to its end in one call, through the images engine the
/// host links, as the converter thread runs it. Tests alone.
#[cfg(test)]
pub(crate) fn decode_here(bytes: &Payload<MediaBytes>) -> Result<DecodedPicture, MediaFailure> {
    let request = decode(bytes.clone())?;
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Images,
        &Payload::new(Vec::new()),
    )
    .map_err(|_| MediaFailure::Unavailable)?;
    converter
        .convert(&request)
        .ok()
        .and_then(from_converted)
        .ok_or(MediaFailure::Undecodable)
}

/// The format a file of a package names for `bytes`, read off their
/// signature. `None` for a format no office file holds.
#[must_use]
pub fn file_format(bytes: &Payload<MediaBytes>) -> Option<ambre_prose_form::ImageFormat> {
    use ambre_prose_form::ImageFormat as Format;
    Some(match image::guess_format(bytes.as_bytes()).ok()? {
        image::ImageFormat::Png => Format::Png,
        image::ImageFormat::Jpeg => Format::Jpeg,
        image::ImageFormat::Gif => Format::Gif,
        image::ImageFormat::Bmp => Format::Bmp,
        image::ImageFormat::Tiff => Format::Tiff,
        _ => return None,
    })
}

/// The size a source file declares, held to [`MAX_SOURCE_EDGE`].
///
/// # Errors
///
/// [`MediaFailure::Undecodable`] for a header this build cannot read, or one
/// past the bound.
pub fn native_size(bytes: &Payload<MediaBytes>) -> Result<Size<Px<Image>>, MediaFailure> {
    let raw = stored_size(bytes).ok_or(MediaFailure::Undecodable)?;
    let zero = Px::<Image>::new(0);
    if raw.width == zero
        || raw.height == zero
        || raw.width > MAX_SOURCE_EDGE
        || raw.height > MAX_SOURCE_EDGE
    {
        return Err(MediaFailure::Undecodable);
    }
    // The size the picture shows at, its orientation applied.
    Ok(if orientation_of(bytes).swaps_sides() {
        Size::new(raw.height, raw.width)
    } else {
        raw
    })
}

/// The size a file's header declares, its orientation not applied. The
/// header of a PNG, a JPEG or a GIF is walked here. Main links no JPEG or GIF
/// decoder (`ARCH-078`), and a PNG decodes in the images module.
fn stored_size(bytes: &Payload<MediaBytes>) -> Option<Size<Px<Image>>> {
    ambre_convert::jpeg::stored_size(bytes)
        .or_else(|| ambre_convert::raster::png_size(bytes))
        .or_else(|| ambre_convert::raster::gif_size(bytes))
}

/// The orientation a JPEG's EXIF states, or upright for any other file.
#[must_use]
pub fn orientation_of(bytes: &Payload<MediaBytes>) -> Orientation {
    orientation_in(bytes.as_bytes())
}

/// The kernel of [`orientation_of`], over the bytes a strip walks too.
fn orientation_in(bytes: &[u8]) -> Orientation {
    let mut at = JPEG_SOI.len();
    if !bytes.starts_with(&JPEG_SOI) {
        return Orientation::Upright;
    }
    while let Some((marker, payload, next)) = jpeg_segment(bytes, at) {
        if marker == APP1
            && let Some(tiff) = payload.strip_prefix(EXIF_ID.as_slice())
        {
            return exif_orientation(tiff);
        }
        if marker == SOS {
            break;
        }
        at = next;
    }
    Orientation::Upright
}

/// The orientation the EXIF block `tiff` states, or upright.
pub(super) fn exif_orientation(tiff: &[u8]) -> Orientation {
    image::metadata::Orientation::from_exif_chunk(tiff).map_or(Orientation::Upright, ours)
}

/// Ours for the `image` crate's orientation.
const fn ours(turn: image::metadata::Orientation) -> Orientation {
    use image::metadata::Orientation as Theirs;
    match turn {
        Theirs::NoTransforms => Orientation::Upright,
        Theirs::FlipHorizontal => Orientation::FlipHorizontal,
        Theirs::Rotate180 => Orientation::Rotate180,
        Theirs::FlipVertical => Orientation::FlipVertical,
        Theirs::Rotate90 => Orientation::Rotate90,
        Theirs::Rotate270 => Orientation::Rotate270,
        Theirs::Rotate90FlipH => Orientation::Transpose,
        Theirs::Rotate270FlipH => Orientation::Transverse,
    }
}

const JPEG_SOI: [u8; 2] = [0xFF, 0xD8];
const APP1: u8 = 0xE1;
const SOS: u8 = 0xDA;
/// What opens the EXIF block of a JPEG, and of some WebP files.
pub(super) const EXIF_ID: [u8; 6] = *b"Exif\0\0";
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The JPEG segment at `at`: its marker, its payload and where the next one
/// starts. `None` past the end, or on bytes that are no segment.
fn jpeg_segment(bytes: &[u8], at: usize) -> Option<(u8, &[u8], usize)> {
    let [0xFF, marker] = *bytes.get(at..at + 2)? else {
        return None;
    };
    let len = usize::from(u16::from_be_bytes(
        bytes.get(at + 2..at + 4)?.try_into().ok()?,
    ));
    let payload = bytes.get(at + 4..(at + 2).checked_add(len)?)?;
    Some((marker, payload, at + 2 + len))
}

/// Whether a JPEG segment of `marker` carries metadata a stored picture
/// leaves out. Those are the EXIF and XMP of APP1, the APP3 to APP12 and
/// APP15 segments, IPTC in APP13, and a comment. The JFIF header, the ICC
/// profile of APP2 and the colour transform of APP14 decode the picture,
/// and stay.
fn is_metadata(marker: u8) -> bool {
    matches!(marker, 0xE1 | 0xE3..=0xED | 0xEF | 0xFE)
}

/// `bytes` with the metadata a stored picture leaves out removed, the
/// pixels untouched (`PROSE-FEAT-326`).
///
/// A JPEG loses its EXIF, XMP, IPTC and comment segments: the location, the
/// device and the dates they hold. A minimal EXIF segment holding its
/// orientation alone takes their place, so it shows as it was taken. A PNG
/// loses its text, time and EXIF chunks.
///
/// # Errors
///
/// [`MediaFailure::Undecodable`] for a file that is neither a PNG nor a
/// JPEG this reader can walk.
pub fn stripped(bytes: &Payload<MediaBytes>) -> Result<Payload<MediaBytes>, MediaFailure> {
    stripped_in(bytes.as_bytes()).map(Payload::new)
}

/// The kernel of [`stripped`]: a walk of the segments over plain bytes.
fn stripped_in(bytes: &[u8]) -> Result<Vec<u8>, MediaFailure> {
    if bytes.starts_with(&PNG_SIGNATURE) {
        return stripped_png(bytes);
    }
    if !bytes.starts_with(&JPEG_SOI) {
        return Err(MediaFailure::Undecodable);
    }
    let turn = orientation_in(bytes);
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&JPEG_SOI);
    if turn != Orientation::Upright {
        out.extend_from_slice(&orientation_segment(turn));
    }
    let mut at = JPEG_SOI.len();
    loop {
        let (marker, _, next) = jpeg_segment(bytes, at).ok_or(MediaFailure::Undecodable)?;
        if marker == SOS {
            // The scan and every byte after it are the pixels: kept whole.
            out.extend_from_slice(bytes.get(at..).ok_or(MediaFailure::Undecodable)?);
            return Ok(out);
        }
        if !is_metadata(marker) {
            out.extend_from_slice(bytes.get(at..next).ok_or(MediaFailure::Undecodable)?);
        }
        at = next;
    }
}

/// An APP1 segment whose EXIF holds one tag: the orientation.
pub(super) fn orientation_segment(turn: Orientation) -> [u8; 36] {
    let mut segment = [0u8; 36];
    let head: [u8; 26] = [
        0xFF, APP1, 0x00, 0x22, b'E', b'x', b'i', b'f', 0, 0, // marker, length, identifier
        b'M', b'M', 0x00, 0x2A, 0x00, 0x00, 0x00, 0x08, // big-endian TIFF, IFD at 8
        0x00, 0x01, // one entry
        0x01, 0x12, 0x00, 0x03, // tag 0x0112, type SHORT
        0x00, 0x00, // the high half of the count
    ];
    let [high, low] = turn.exif().to_be_bytes();
    let tail: [u8; 10] = [
        0x00, 0x01, // the low half of the count: one value
        high, low, 0x00, 0x00, // the value, padded
        0x00, 0x00, 0x00, 0x00, // no next IFD
    ];
    segment[..26].copy_from_slice(&head);
    segment[26..].copy_from_slice(&tail);
    segment
}

/// A PNG without its `tEXt`, `zTXt`, `iTXt`, `tIME` and `eXIf` chunks. Each
/// chunk kept is copied with its own CRC, so nothing is recomputed.
fn stripped_png(bytes: &[u8]) -> Result<Vec<u8>, MediaFailure> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&PNG_SIGNATURE);
    let mut at = PNG_SIGNATURE.len();
    while at < bytes.len() {
        let len = bytes
            .get(at..at + 4)
            .and_then(|b| b.try_into().ok())
            .map(u32::from_be_bytes)
            .ok_or(MediaFailure::Undecodable)?;
        let end = usize::try_from(len)
            .ok()
            .and_then(|len| at.checked_add(12)?.checked_add(len))
            .filter(|end| *end <= bytes.len())
            .ok_or(MediaFailure::Undecodable)?;
        let kind = bytes.get(at + 4..at + 8).ok_or(MediaFailure::Undecodable)?;
        if !matches!(kind, b"tEXt" | b"zTXt" | b"iTXt" | b"tIME" | b"eXIf") {
            out.extend_from_slice(bytes.get(at..end).ok_or(MediaFailure::Undecodable)?);
        }
        if kind == b"IEND" {
            return Ok(out);
        }
        at = end;
    }
    Err(MediaFailure::Undecodable)
}

/// A stored picture as a print draws it: its file, never decoded here.
/// `None` for a file that is neither a PNG nor a JPEG.
#[must_use]
pub fn printed(bytes: &Payload<MediaBytes>) -> Option<PrintedPicture> {
    let format = if bytes.as_bytes().starts_with(&PNG_SIGNATURE) {
        ambre_draw::EncodedFormat::Png
    } else if bytes.as_bytes().starts_with(&JPEG_SOI) {
        ambre_draw::EncodedFormat::Jpeg
    } else {
        return None;
    };
    Some(PrintedPicture {
        format,
        bytes: bytes.clone(),
        size: stored_size(bytes)?,
        orientation: orientation_of(bytes),
    })
}

/// The size `native` is decoded at: itself within [`CACHE_EDGE`], else
/// scaled down to it on its longer edge, its ratio kept.
#[must_use]
pub fn cache_size(native: Size<Px<Image>>) -> Size<Px<Image>> {
    let longer = native.width.max(native.height);
    if longer <= CACHE_EDGE {
        return native;
    }
    let scale = f64::from(CACHE_EDGE.get()) / f64::from(longer.get());
    let fit = |side: Px<Image>| {
        // The result fits the cache edge, so the cast cannot truncate.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a side scaled under the cache edge"
        )]
        let scaled = (f64::from(side.get()) * scale).round() as u32;
        Px::<Image>::new(scaled.max(1))
    };
    Size::new(fit(native.width), fit(native.height))
}

/// The display size a picture of `native` pixels takes when it is inserted:
/// one image pixel to one page pixel, clamped (`PROSE-FEAT-059`).
#[must_use]
pub fn display_of_native(native: Size<Px<Image>>) -> DisplaySize {
    // A pixel count under the source bound is exact in an `f32`.
    #[expect(clippy::cast_precision_loss, reason = "under the source bound")]
    let size = Size::new(
        Px::<Doc>::new(native.width.get() as f32),
        Px::<Doc>::new(native.height.get() as f32),
    );
    clamp_display(size).unwrap_or(Size::new(Px::new(1.0), Px::new(1.0)))
}

/// Why a resize was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeRefusal {
    /// A width or a height of zero, or one that is not a number: a picture
    /// of no area is not a state (`PROSE-FEAT-058`).
    NoArea,
}

/// `size` with each dimension rounded and clamped to [`MAX_DISPLAY_EDGE`]
/// (`PROSE-FEAT-059`).
///
/// # Errors
///
/// [`ResizeRefusal::NoArea`] for a dimension under one pixel once rounded,
/// or one that is not finite (`PROSE-FEAT-058`).
pub fn clamp_display(size: DisplaySize) -> Result<DisplaySize, ResizeRefusal> {
    let side = |px: Px<Doc>| {
        if !px.is_finite() {
            return Err(ResizeRefusal::NoArea);
        }
        let rounded = px.round();
        if rounded < Px::new(1.0) {
            return Err(ResizeRefusal::NoArea);
        }
        Ok(rounded.min(MAX_DISPLAY_EDGE))
    };
    Ok(Size::new(side(size.width)?, side(size.height)?))
}

/// The size a resize asks for, its proportions kept when they are locked
/// (`PROSE-FEAT-214`, `PROSE-FEAT-215`).
///
/// With the aspect locked, the dimension that moved most against `stored`
/// drives. The other follows `ratio`, the decoded picture's width over its
/// height, or the ratio of `stored` when nothing is decoded.
#[must_use]
pub fn locked_size(
    asked: DisplaySize,
    stored: DisplaySize,
    lock: AspectLock,
    decoded: Option<Size<Px<Image>>>,
) -> DisplaySize {
    if lock == AspectLock::Free {
        return asked;
    }
    // A pixel count under the source bound is exact in an `f32`.
    #[expect(clippy::cast_precision_loss, reason = "under the source bound")]
    let ratio = decoded
        .filter(|size| size.height.get() > 0 && size.width.get() > 0)
        .map(|size| size.width.get() as f32 / size.height.get() as f32)
        .or_else(|| {
            (stored.height > Px::ZERO && stored.width > Px::ZERO)
                .then(|| stored.width / stored.height)
        });
    let Some(ratio) = ratio.filter(|ratio| ratio.is_finite() && *ratio > 0.0) else {
        return asked;
    };
    let moved_x = (asked.width - stored.width).abs();
    let moved_y = (asked.height - stored.height).abs();
    if moved_x >= moved_y {
        Size::new(asked.width, asked.width / ratio)
    } else {
        Size::new(asked.height * ratio, asked.height)
    }
}

/// The box the layout draws a picture in. Each side is scaled down
/// together when the column is narrower than the stored width. The document
/// keeps the stored size (`PROSE-FEAT-317`).
#[must_use]
pub fn laid_size(stored: DisplaySize, column: Px<Doc>) -> DisplaySize {
    if stored.width <= column || stored.width <= Px::ZERO || column <= Px::ZERO {
        return stored;
    }
    let scale = column / stored.width;
    Size::new(column, stored.height * scale)
}

/// Where the left edge of a box `width` wide stands in a text column
/// `column` wide, from the left edge of that column (`PROSE-UI-492`).
///
/// The one computation of the position of a picture. The page, the PDF, the
/// hit test, the handles and the preview of a resize read what it answers. A
/// box wider than the column answers a negative offset for the centre and for
/// the right, which a preview reads. The layout never lays such a box out
/// ([`laid_size`]).
#[must_use]
pub fn laid_left(align: crate::message::ImageAlign, width: Px<Doc>, column: Px<Doc>) -> Px<Doc> {
    use crate::message::ImageAlign;
    match align {
        ImageAlign::Block | ImageAlign::Left => Px::ZERO,
        ImageAlign::Center => (column - width) / 2.0,
        ImageAlign::Right => column - width,
    }
}

/// What an image block stores (`ambre-spec-prose-schema.md section 3`).
/// A peer wrote it, so each field reads as its default when it holds no value
/// of its type.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageRecord {
    /// The address the media flow gave the bytes, or `None` for a text that
    /// spells no address.
    pub address: Option<Validated<ContentHash>>,
    pub alt: Validated<ambre_core::AltText>,
    pub caption: Validated<ambre_core::Caption>,
    /// The stored display size. A side that holds nothing reads as zero.
    pub size: DisplaySize,
    pub align: crate::message::ImageAlign,
    /// Where the text runs, or `None` for a word this build does not know. It
    /// reads as alone, and an export names it (`PROSE-186`).
    pub wrap: Option<crate::message::ImageWrap>,
    /// The distance between the picture and the text beside it.
    pub distance: PrintLength<Pt>,
}

ambre_core::crdt_names! {
    /// The words a picture stores for the text around it. A picture that
    /// stores none stands alone.
    pub(crate) enum WrapWord {
        Side = "side",
    }
}

/// The distance a picture that stores none keeps from its text: 3 mm.
const DISTANCE: PrintLength<Pt> = PrintLength::<Pt>::new(8.5);

/// The widest distance between a picture and its text: an inch.
const MAX_DISTANCE: PrintLength<Pt> = PrintLength::<Pt>::new(72.0);

/// Whether a picture may stand `distance` from its text (`PROSE-187`).
pub(crate) fn admits_distance(distance: PrintLength<Pt>) -> bool {
    distance.is_finite() && distance >= PrintLength::<Pt>::ZERO && distance <= MAX_DISTANCE
}

/// The distance a file states, held to what a picture may store.
pub(crate) fn held_distance(distance: PrintLength<Pt>) -> PrintLength<Pt> {
    if distance.is_finite() {
        distance.max(PrintLength::<Pt>::ZERO).min(MAX_DISTANCE)
    } else {
        DISTANCE
    }
}

/// The record of the live image block `id`, or `None` for any other block.
pub(crate) fn read_image(tree: &loro::LoroTree, id: &loro::TreeID) -> Option<ImageRecord> {
    use crate::logic::document::AttrKey;
    use loro::LoroValue;
    if crate::logic::document::block_type_of(tree, id) != Some(crate::message::BlockType::Image) {
        return None;
    }
    let attrs = crate::logic::document::attrs_read(tree, id);
    let value = |key: AttrKey| attrs.as_ref().and_then(|attrs| attrs.value(key));
    let text = |key: AttrKey| match value(key) {
        Some(LoroValue::String(text)) => text.to_string(),
        _ => String::new(),
    };
    // A stored side is a whole number of pixels under the display bound, so
    // it is exact in an `f32`. A peer writes it, and it is held to that bound
    // before the cast. A side of 1e300 cast to an `f32` is infinite
    // (`PROSE-155`, audit `W457`).
    #[expect(clippy::cast_precision_loss, reason = "a stored display side")]
    let side = |key: AttrKey| match value(key) {
        Some(LoroValue::I64(n)) => Px::<Doc>::new(n.clamp(0, 1 << 24) as f32).min(MAX_DISPLAY_EDGE),
        Some(LoroValue::Double(n)) if n.is_finite() => {
            Px::<Doc>::new(n.clamp(0.0, f64::from(MAX_DISPLAY_EDGE.get())) as f32)
        }
        _ => Px::ZERO,
    };
    let align = match value(AttrKey::ImageAlign) {
        Some(LoroValue::I64(n)) => {
            crate::message::ImageAlign::from_byte(u8::try_from(n).unwrap_or(0))
        }
        _ => crate::message::ImageAlign::Block,
    };
    let wrap = match value(AttrKey::ImageWrap) {
        None => Some(crate::message::ImageWrap::Alone),
        Some(LoroValue::String(word)) => <WrapWord as ambre_core::crdt::CrdtName>::parse(&word)
            .map(|WrapWord::Side| crate::message::ImageWrap::Side),
        Some(_) => None,
    };
    Some(ImageRecord {
        wrap,
        distance: attrs
            .as_ref()
            .and_then(|attrs| read_pt(attrs, AttrKey::ImageDistance))
            .filter(|distance| admits_distance(*distance))
            .unwrap_or(DISTANCE),
        address: Validated::<ContentHash>::parse(text(AttrKey::ContentHash)).ok(),
        alt: Validated::new(text(AttrKey::ImageAlt)),
        caption: Validated::new(text(AttrKey::ImageCaption)),
        size: Size::new(side(AttrKey::ImageWidth), side(AttrKey::ImageHeight)),
        align,
    })
}

/// One tick of the cache's paint clock: the later a picture was painted, the
/// later it is evicted.
pub enum PaintTick {}

impl ambre_core::SeqKind for PaintTick {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PaintTick");
}

/// Where one address stands in a session (`PROSE-FEAT-207`). An address the
/// cache holds no entry for is unasked.
#[derive(Clone, Debug, PartialEq)]
enum Entry {
    /// Asked for, waiting on the Sync worker. Never evicted
    /// (`PROSE-FEAT-055`).
    Loading,
    Ready(Arc<DecodedPicture>),
    /// Failed for good: never asked again without a gesture
    /// (`PROSE-FEAT-057`).
    Failed(MediaFailure),
}

/// The decoded pictures of one document, held under a cap in decoded bytes
/// (`PROSE-FEAT-054`). It lives on the Logic thread and dies with the
/// session: nothing of it reaches the document (`PROSE-FEAT-207`).
#[derive(Debug, Default)]
pub struct PictureCache {
    entries: HashMap<Validated<ContentHash>, (Entry, Seq<PaintTick>)>,
    held: Count<Octets>,
    clock: Seq<PaintTick>,
}

/// What [`PictureCache::want`] decided for one address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// Unasked until now: the caller asks the Sync worker for it.
    Fetch,
    /// Already asked, decoded or failed: nothing to ask.
    Held,
}

impl PictureCache {
    /// The decoded bytes held now.
    #[must_use]
    pub fn held(&self) -> Count<Octets> {
        self.held
    }

    /// What the view shows for `address`.
    #[must_use]
    pub fn shown(&self, address: &Validated<ContentHash>) -> PictureShown {
        match self.entries.get(address).map(|(entry, _)| entry) {
            Some(Entry::Ready(picture)) => PictureShown::Ready(Arc::clone(picture)),
            Some(Entry::Failed(failure)) => PictureShown::Failed(*failure),
            Some(Entry::Loading) | None => PictureShown::Waiting,
        }
    }

    /// The decoded picture of `address`, if the cache holds it.
    #[must_use]
    pub fn decoded(&self, address: &Validated<ContentHash>) -> Option<Arc<DecodedPicture>> {
        match self.entries.get(address) {
            Some((Entry::Ready(picture), _)) => Some(Arc::clone(picture)),
            _ => None,
        }
    }

    /// Whether `address` waits on the Sync worker.
    #[must_use]
    pub fn is_loading(&self, address: &Validated<ContentHash>) -> bool {
        matches!(self.entries.get(address), Some((Entry::Loading, _)))
    }

    /// Mark `address` painted now, and say whether it must be asked for. An
    /// unasked address turns `Loading`. A failed one stays failed
    /// (`PROSE-FEAT-057`).
    pub fn want(&mut self, address: &Validated<ContentHash>) -> Want {
        self.clock = self.clock.next();
        let now = self.clock;
        match self.entries.get_mut(address) {
            Some((_, painted)) => {
                *painted = now;
                Want::Held
            }
            None => {
                self.entries.insert(address.clone(), (Entry::Loading, now));
                Want::Fetch
            }
        }
    }

    /// Hold `picture` for `address`, then evict until the total fits
    /// (`PROSE-FEAT-223`, `PROSE-FEAT-286`). Returns the addresses evicted,
    /// which are unasked again: the caller tells the view to let go of them.
    pub fn insert(
        &mut self,
        address: &Validated<ContentHash>,
        picture: Arc<DecodedPicture>,
    ) -> Vec<Validated<ContentHash>> {
        self.clock = self.clock.next();
        let held = picture.held();
        if let Some((Entry::Ready(old), _)) = self.entries.get(address) {
            self.held = self.held.minus(old.held());
        }
        self.entries
            .insert(address.clone(), (Entry::Ready(picture), self.clock));
        self.held = self.held.plus(held);
        self.evict(address)
    }

    /// Record that `address` failed for good.
    pub fn fail(&mut self, address: &Validated<ContentHash>, failure: MediaFailure) {
        self.clock = self.clock.next();
        if let Some((Entry::Ready(old), _)) = self.entries.get(address) {
            self.held = self.held.minus(old.held());
        }
        self.entries
            .insert(address.clone(), (Entry::Failed(failure), self.clock));
    }

    /// Put `address` back to unasked, whatever it was (`PROSE-FEAT-221`).
    /// Another address is not touched (`PROSE-FEAT-222`).
    pub fn forget(&mut self, address: &Validated<ContentHash>) {
        if let Some((Entry::Ready(old), _)) = self.entries.remove(address) {
            self.held = self.held.minus(old.held());
        }
    }

    /// Drop the least recently painted decoded pictures until the total fits
    /// the cap. A transfer in flight is never chosen, and neither is `kept`,
    /// the picture just held: one entry stands even over the cap
    /// (`PROSE-FEAT-055`, `PROSE-FEAT-224`).
    fn evict(&mut self, kept: &Validated<ContentHash>) -> Vec<Validated<ContentHash>> {
        let mut evicted = Vec::new();
        while self.held > CACHE_CAP {
            let victim = self
                .entries
                .iter()
                .filter(|(address, (entry, _))| {
                    *address != kept && matches!(entry, Entry::Ready(_))
                })
                .min_by_key(|(_, (_, painted))| *painted)
                .map(|(address, _)| address.clone());
            let Some(victim) = victim else {
                break;
            };
            self.forget(&victim);
            evicted.push(victim);
        }
        evicted
    }
}

/// The unit tests of the `picture` module.
#[cfg(test)]
#[path = "picture_tests.rs"]
pub(crate) mod tests;
