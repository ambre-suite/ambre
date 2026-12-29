//! What a page adds to a picture: its display size, its place and its record
//! (`features/ambre-spec-prose-images.md section 3`).
//!
//! The bounds of a file, its decode, its metadata and the cache of decoded
//! pictures are `ambre_convert::picture`, which every application shares.
//! The Logic thread holds one [`PictureCache`] per document, asks the Sync
//! worker for the bytes, and hands each decode to the converter thread.

use super::values::read_pt;
use ambre_core::{
    ContentHash, Doc, Image, MediaBytes, Payload, PrintLength, Pt, Px, Size, Validated,
};

use crate::message::{AspectLock, DisplaySize};
#[cfg(test)]
use crate::message::{DecodedPicture, MediaFailure};

// The rules every application holds a picture to, beside those of a page.
pub use ambre_convert::picture::{
    CACHE_CAP, CACHE_EDGE, EXIF_ID, MAX_SOURCE_EDGE, PictureCache, Want, cache_size, decode,
    exif_orientation, from_converted, native_size, orientation_of, orientation_segment, printed,
    stripped,
};

/// The largest display edge the document stores (`PROSE-FEAT-059`). Past it
/// no page can show the picture, and the layout cost is unbounded
/// (`ambre-spec-budgets.md section 6`).
pub const MAX_DISPLAY_EDGE: Px<Doc> = Px::new(4096.0);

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

/// The unit tests of the `picture` module.
#[cfg(test)]
#[path = "picture_tests.rs"]
pub(crate) mod tests;
