//! What pass 1 measures of a picture: its box, its alternative text, its
//! caption, and the room it opens to the text after it
//! (`features/ambre-spec-prose-images.md section 3`).

use super::beside::{BesideRoom, PictureSide};
use super::measure::{EffectiveStyle, Measurer};
use super::run::ShapedRun;
use super::shaped::{PictureShape, TextBeside};
use crate::logic::document::picture::{ImageRecord, laid_left, laid_size, read_image};
use crate::logic::layout::pass::Place;
use crate::message::{ImageAlign, ImageWrap};
use ambre_core::{Doc, PrintLength, Px, Size, Validated};
use loro::{LoroTree, TreeID};

/// A picture's box, its alternative text and its caption.
///
/// The stored size is a display size in pixels, never the native one
/// (`ambre-spec-prose-schema.md section 3`). A box wider than the text is
/// scaled down to it, its ratio kept, and the document keeps the stored size
/// (`PROSE-FEAT-317`). The alignment puts the box at the left edge of the
/// text, in its middle or at its right edge (`PROSE-UI-492`). The caption
/// follows it (`PROSE-UI-493`). A picture that declares no size is
/// measured on its caption alone.
///
/// Beside a text, the caption keeps to the width of the box
/// (`PROSE-FEAT-540`). The room comes back with the shape, `None` for a
/// picture that stands alone on its lines.
pub(super) fn picture_shape(
    measurer: &mut Measurer,
    (tree, id): (&LoroTree, &TreeID),
    style: &EffectiveStyle,
    content: Px<Doc>,
    place: Place,
) -> (PictureShape, Option<BesideRoom>) {
    let text_width = style.text_width(content);
    let record = read_image(tree, id).unwrap_or_else(|| ImageRecord {
        address: None,
        alt: Validated::default(),
        caption: Validated::default(),
        size: Size::new(Px::ZERO, Px::ZERO),
        align: ImageAlign::Block,
        wrap: None,
        distance: PrintLength::ZERO,
    });
    let align = record.align;
    let laid = laid_size(record.size, text_width);
    // Indents wider than the page leave no column, and the box then stands at
    // the left edge.
    let x = style.indent_left + laid_left(align, laid.width, text_width).max(Px::ZERO);
    let shaped = |measurer: &mut Measurer, text: &str, style: &EffectiveStyle, width: Px<Doc>| {
        (!text.is_empty() && width > Px::ZERO).then(|| measurer.measure_run(text, style, width).1)
    };
    // 9 points under a text of 11 (`PROSE-UI-682`).
    let caption_style = EffectiveStyle {
        align: align.of_text(),
        font_size: style.font_size * (9.0 / 11.0),
        ..style.clone()
    };
    let mut shape = PictureShape {
        address: record.address,
        align,
        column: text_width,
        x,
        width: laid.width,
        height: laid.height,
        alt: shaped(measurer, record.alt.as_str(), style, laid.width),
        caption: None,
        beside: TextBeside::Alone,
        distance: record.distance,
    };
    let side = match align {
        ImageAlign::Block | ImageAlign::Left => Some(PictureSide::Left),
        ImageAlign::Right => Some(PictureSide::Right),
        ImageAlign::Center => None,
    };
    if let Some(side) =
        side.filter(|_| record.wrap == Some(ImageWrap::Side) && place == Place::Flow)
    {
        let in_box = EffectiveStyle {
            indent_left: x,
            ..caption_style.clone()
        };
        let caption = shaped(measurer, record.caption.as_str(), &in_box, laid.width);
        let room = BesideRoom::opened(
            side,
            (x, laid.width, laid.height + height_of(caption.as_ref())),
            record.distance.to_doc_px(),
            (text_width, content),
        );
        if room.is_some() {
            shape.beside = TextBeside::Runs;
            shape.caption = caption;
            return (shape, room);
        }
        shape.beside = TextBeside::NoRoom;
    }
    shape.caption = shaped(
        measurer,
        record.caption.as_str(),
        &caption_style,
        text_width,
    );
    (shape, None)
}

/// The height of a caption, zero for none.
pub(super) fn height_of(caption: Option<&ShapedRun>) -> Px<Doc> {
    caption.map_or(Px::ZERO, |caption| caption.data().height())
}
