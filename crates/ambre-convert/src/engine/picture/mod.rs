//! The picture decoders of the images module, and the pixel work they share:
//! the scale, the turn and the EXIF orientation reader (`crate::jpeg`,
//! `crate::raster`).
//!
//! Each decoder is a child module, so the shared helpers stay private to
//! this module and its children.

/// The JPEG decoder.
pub(in crate::engine) mod jpeg;
/// The pixel work the decoders share: the scale, the turn and the EXIF orientation.
pub(super) mod pixels;
/// The PNG decoder, and the bounds the GIF decoder shares.
pub(in crate::engine) mod png;
/// The GIF decoder.
#[cfg(feature = "images")]
pub(in crate::engine) mod raster;
