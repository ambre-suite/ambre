//! The one picture of a pasted page, for an application that holds no form of
//! Prose.

use ambre_core::{MediaBytes, Payload};
use ambre_prose_form::clip::{ClipBlock, ClipCell, ClipFile, ClipItem, ClipKind};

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
pub fn first_picture(items: &[ClipItem]) -> Option<PastedPicture> {
    // Plain loops, since the Main instance holds this: `ClipItem::flattened`
    // brings its iterators with it.
    for item in items {
        match item {
            ClipItem::Block(block) => {
                if let Some(picture) = picture_of(block) {
                    return Some(picture);
                }
            }
            ClipItem::Table(table) => {
                for row in &table.rows {
                    for cell in &row.cells {
                        let ClipCell::Own(blocks) = cell else {
                            continue;
                        };
                        for block in blocks {
                            if let Some(picture) = picture_of(block) {
                                return Some(picture);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn picture_of(block: &ClipBlock) -> Option<PastedPicture> {
    let ClipKind::Picture(picture) = &block.kind else {
        return None;
    };
    match &picture.file {
        ClipFile::Whole(file) => Some(PastedPicture::Whole(file.clone())),
        ClipFile::TooLarge => Some(PastedPicture::TooLarge),
        ClipFile::Missing => None,
    }
}
