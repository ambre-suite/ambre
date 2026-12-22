//! The picture the user chose, made an avatar. It is cropped to its centred
//! square, scaled to the avatar edge and encoded as JPEG under the cap
//! (`PROFILE-012`).
//!
//! The browser's own decoder and encoder do the work on a canvas off the page,
//! so the worker ships no image codec. The work runs here, off the UI thread,
//! so a large photo costs the page no frame.

use ambre_core::{AvatarJpeg, Image, LocalFailure, Payload, PictureFile, Px};
use ambre_protocol::{AVATAR_EDGE, check_avatar_size};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// The square a picture is cropped to before it is scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Crop {
    /// The left edge of the square in the source picture.
    pub(crate) left: Px<Image>,
    /// The top edge of the square in the source picture.
    pub(crate) top: Px<Image>,
    /// The side of the square: the shorter side of the source picture.
    pub(crate) side: Px<Image>,
}

/// The centred square of a picture of `width` by `height`: the longer side
/// loses an equal share at each end.
pub(crate) fn centred_square(width: Px<Image>, height: Px<Image>) -> Crop {
    let side = width.get().min(height.get());
    Crop {
        left: Px::new(width.get().saturating_sub(side) / 2),
        top: Px::new(height.get().saturating_sub(side) / 2),
        side: Px::new(side),
    }
}

/// The JPEG qualities the worker tries in turn, finest first. It keeps the
/// first encoding under the cap, and refuses the picture past the last one.
const JPEG_QUALITIES: [f64; 6] = [0.9, 0.8, 0.7, 0.6, 0.5, 0.4];

/// The avatar picture of `file`: its centred square at the avatar edge, as a
/// JPEG under the cap.
///
/// # Errors
///
/// A file the browser cannot decode is [`LocalFailure::PictureUnreadable`].
/// A picture that stays past the cap at the coarsest quality is
/// [`LocalFailure::PictureTooLarge`].
pub async fn encode_avatar(
    file: &Payload<PictureFile>,
) -> Result<Payload<AvatarJpeg>, LocalFailure> {
    let canvas = scaled(file)
        .await
        .map_err(|_| LocalFailure::PictureUnreadable)?;
    for quality in JPEG_QUALITIES {
        let bytes = jpeg(&canvas, quality)
            .await
            .map_err(|_| LocalFailure::PictureUnreadable)?;
        let size = ambre_core::Count::new(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
        if check_avatar_size(size).is_ok() {
            return Ok(Payload::new(bytes));
        }
    }
    Err(LocalFailure::PictureTooLarge)
}

/// The centred square of the picture of `file`, drawn at the avatar edge.
async fn scaled(file: &Payload<PictureFile>) -> Result<web_sys::OffscreenCanvas, JsValue> {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(file.as_bytes()));
    let blob = web_sys::Blob::new_with_u8_array_sequence(&parts)?;
    // A worker and a window both answer `createImageBitmap`, and the call
    // reaches it by name, so the worker's tests run on a page as well.
    let scope: web_sys::WorkerGlobalScope = js_sys::global().unchecked_into();
    let bitmap: web_sys::ImageBitmap = JsFuture::from(scope.create_image_bitmap_with_blob(&blob)?)
        .await?
        .dyn_into()?;
    let crop = centred_square(
        Px::<Image>::new(bitmap.width()),
        Px::<Image>::new(bitmap.height()),
    );
    let edge = AVATAR_EDGE.get();
    let canvas = web_sys::OffscreenCanvas::new(edge, edge)?;
    let context: web_sys::OffscreenCanvasRenderingContext2d =
        canvas.get_context("2d")?.ok_or(JsValue::NULL)?.dyn_into()?;
    let side = f64::from(crop.side.get());
    context.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
        &bitmap,
        f64::from(crop.left.get()),
        f64::from(crop.top.get()),
        side,
        side,
        0.0,
        0.0,
        f64::from(edge),
        f64::from(edge),
    )?;
    bitmap.close();
    Ok(canvas)
}

/// The JPEG encoding of `canvas` at `quality`.
async fn jpeg(canvas: &web_sys::OffscreenCanvas, quality: f64) -> Result<Vec<u8>, JsValue> {
    let options = web_sys::ImageEncodeOptions::new();
    options.set_type("image/jpeg");
    options.set_quality(quality);
    let blob: web_sys::Blob = JsFuture::from(canvas.convert_to_blob_with_options(&options)?)
        .await?
        .dyn_into()?;
    let buffer = JsFuture::from(blob.array_buffer()).await?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// The host tests of the crop.
#[cfg(test)]
#[path = "avatar_picture_tests.rs"]
mod tests;
