//! The encoding of an avatar picture, on the browser's own codecs
//! (`PROFILE-012`).
//!
//! The worker decodes and encodes through `createImageBitmap` and an
//! `OffscreenCanvas`, so this test runs under `wasm-bindgen-test-runner` in
//! headless Chrome (`just test-wasm`). On the host target the whole file is
//! empty.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_core::{LocalFailure, Payload, PictureFile};
use ambre_protocol::{AVATAR_EDGE, check_avatar_size};
use ambre_sync::encode_avatar;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

/// The bytes of a PNG of `width` by `height`, painted in one colour.
async fn png(width: u32, height: u32) -> Payload<PictureFile> {
    let canvas = web_sys::OffscreenCanvas::new(width, height).unwrap();
    let context: web_sys::OffscreenCanvasRenderingContext2d = canvas
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    context.set_fill_style_str("#c9a227");
    context.fill_rect(0.0, 0.0, f64::from(width), f64::from(height));
    let blob: web_sys::Blob = JsFuture::from(canvas.convert_to_blob().unwrap())
        .await
        .unwrap()
        .dyn_into()
        .unwrap();
    let buffer = JsFuture::from(blob.array_buffer()).await.unwrap();
    Payload::new(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// `PROFILE-012`: a wide picture leaves as a JPEG square at the avatar edge,
/// under the cap, which the browser decodes back.
#[wasm_bindgen_test]
async fn a_wide_picture_leaves_as_a_jpeg_square_under_the_cap() {
    let picture = encode_avatar(&png(900, 500).await).await.unwrap();
    let bytes = picture.as_bytes();
    assert_eq!(
        bytes[..2],
        [0xff, 0xd8],
        "a JPEG starts with its SOI marker"
    );
    let size = ambre_core::Count::new(u64::try_from(bytes.len()).unwrap());
    assert!(check_avatar_size(size).is_ok());

    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).unwrap();
    let scope: web_sys::WorkerGlobalScope = js_sys::global().unchecked_into();
    let decoded: web_sys::ImageBitmap =
        JsFuture::from(scope.create_image_bitmap_with_blob(&blob).unwrap())
            .await
            .unwrap()
            .dyn_into()
            .unwrap();
    assert_eq!(
        (decoded.width(), decoded.height()),
        (AVATAR_EDGE.get(), AVATAR_EDGE.get())
    );
}

/// `PROFILE-012`: a file the browser cannot decode is refused, and nothing
/// leaves.
#[wasm_bindgen_test]
async fn a_file_that_is_no_picture_is_refused() {
    let file = Payload::<PictureFile>::new(b"not a picture".to_vec());
    assert_eq!(
        encode_avatar(&file).await.map(|_| ()),
        Err(LocalFailure::PictureUnreadable)
    );
}
