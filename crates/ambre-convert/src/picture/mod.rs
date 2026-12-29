//! The pictures a document stores: the bounds of a file, its decode, its
//! metadata and the cache of the decoded ones.
//!
//! An application that stores pictures holds them to these rules. Nothing
//! here touches a document, the network or a key, and no picture decodes
//! here. A [`decode`] is a request the images module answers, on the
//! converter thread.

/// The decoded pictures of one document.
mod cache;
/// The bounds of a file, its decode and its size.
mod decode;
/// What a stored file loses, and the orientation it keeps.
mod metadata;
/// What a view and a print hold of a picture.
mod shown;

pub use cache::{CACHE_CAP, PaintTick, PictureCache, Want};
pub use decode::{
    CACHE_EDGE, MAX_SOURCE_EDGE, cache_size, decode, from_converted, native_size, printed,
};
pub use metadata::{
    EXIF_ID, exif_orientation, orientation_of, orientation_segment, stripped, turned,
};
pub use shown::{DecodedPicture, MediaFailure, PictureShown, PrintedPicture, upright};
