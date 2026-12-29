//! A picture over the cells, on the screen and on a page.

use ambre_convert::picture::upright;
use ambre_core::{ContentHash, Px, Surface, Validated};
use ambre_draw::{Color, DrawSurface, EncodedImage, ImageKey, ImageSource, Line, Rect};

use crate::message::PictureShown;

/// The colours of the box of a picture that shows no samples.
#[derive(Clone, Copy, Debug)]
pub struct PictureInks {
    pub text: Color,
    pub rule: Color,
    pub error: Color,
}

impl PictureInks {
    /// The colours `palette` gives it.
    #[must_use]
    pub const fn of(palette: &ambre_canvas::Palette) -> Self {
        Self {
            text: palette.cell_text,
            rule: palette.sheet_border,
            error: palette.cell_error,
        }
    }
}

/// Draw the picture at `address` in the box `at`. One whose file is not here
/// yet draws a grey box, and one that failed a crossed one.
pub fn draw_picture_on<S: DrawSurface + ?Sized>(
    surface: &mut S,
    address: Option<&Validated<ContentHash>>,
    shown: &PictureShown,
    at: Rect,
    inks: PictureInks,
) {
    let line = Px::<Surface>::new(1.0);
    let edge = at.inflate(-0.5, -0.5);
    match (address, shown) {
        (Some(address), PictureShown::Ready(picture)) => surface.draw_image(
            &ImageSource {
                key: ImageKey::from_address(address),
                pixels: &picture.pixels,
                size: picture.size,
            },
            at,
        ),
        (Some(address), PictureShown::Printed(file)) => {
            let image = EncodedImage {
                key: ImageKey::from_address(address),
                format: file.format,
                bytes: &file.bytes,
                size: file.size,
            };
            surface.push_transform(upright(at, file.orientation));
            surface.draw_encoded_image(&image, Rect::new(0.0, 0.0, 1.0, 1.0));
            surface.pop_transform();
        }
        (None, _) | (_, PictureShown::Failed(_)) => {
            surface.fill_rect(at, inks.error.multiply_alpha(0.08));
            surface.stroke_rect(edge, inks.error, line);
            for (from, to) in [
                ((at.x0, at.y0), (at.x1, at.y1)),
                ((at.x0, at.y1), (at.x1, at.y0)),
            ] {
                surface.stroke_line(Line::new(from, to), inks.error, line);
            }
        }
        (_, PictureShown::Waiting) => {
            surface.fill_rect(at, inks.text.multiply_alpha(0.06));
            surface.stroke_rect(edge, inks.rule, line);
        }
    }
}
