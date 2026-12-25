//! The one picture of a pasted page, for an application that holds no form of
//! Prose.

use ambre_core::{MediaBytes, Payload};
use ambre_prose_form::clip::{ClipFile, ClipItem, ClipKind};

/// The file of a picture a pasted page carries.
#[derive(Clone, Debug, PartialEq)]
pub enum PastedPicture {
    Whole(Payload<MediaBytes>),
    /// It passes the bound of what a copy carries.
    TooLarge,
}

/// The first picture of `items` whose file the clipboard carries. A picture
/// the page names by an address alone is none: nothing fetches it.
#[must_use]
pub fn first_picture(items: Vec<ClipItem>) -> Option<PastedPicture> {
    items
        .into_iter()
        .flat_map(ClipItem::flattened)
        .find_map(|block| match block.kind {
            ClipKind::Picture(picture) => match picture.file {
                ClipFile::Whole(file) => Some(PastedPicture::Whole(file)),
                ClipFile::TooLarge => Some(PastedPicture::TooLarge),
                ClipFile::Missing => None,
            },
            _ => None,
        })
}
