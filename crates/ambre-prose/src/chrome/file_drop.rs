//! The files dropped on the page, sorted by what the page does with each. The
//! kinds are those its two pickers offer (`PROSE-UI-601`, `PROSE-IO-193`).

use ambre_chrome::{FileAccept, Toasts};
use ambre_core::{Commands, MediaType, StaticKey};

use crate::ui::commands::IMPORT;

/// What a drop gives the page.
pub struct DroppedFiles {
    /// The pictures, in the order of the drop.
    pub pictures: Vec<web_sys::File>,
    /// The one document, with the command whose picker offers it.
    pub document: Option<(StaticKey<Commands>, web_sys::File)>,
}

impl DroppedFiles {
    /// Sort the files of a drop, and tell the user once of those left out
    /// (`PROSE-UI-600`). An import is one long change with one report. So two
    /// documents at once are both left out, and the page picks none for the
    /// user.
    #[must_use]
    pub fn sort(files: Vec<web_sys::File>, toasts: Toasts) -> Self {
        let mut pictures = Vec::new();
        let mut documents = Vec::new();
        let mut others = Vec::new();
        for file in files {
            match kind_of(&MediaType::new(file.type_()), Some(&file)) {
                Some(FileAccept::Picture) => pictures.push(file),
                Some(_) => documents.push(file),
                None => others.push(file),
            }
        }
        if documents.len() > 1 {
            others.append(&mut documents);
        }
        if !others.is_empty() {
            toasts.warning(ambre_commands::tr!(
                "A page takes PNG or JPEG pictures, and one document at a time: Word, OpenDocument, HTML or Markdown."
            ));
        }
        Self {
            pictures,
            document: documents.pop().map(|file| (IMPORT, file)),
        }
    }
}

/// The command a user must be able to run to drop a file on the page.
#[must_use]
pub const fn drop_command() -> StaticKey<Commands> {
    IMPORT
}

/// The first item of a drag that is a picture the page takes. A drag names
/// the media type of its files, and their names only once they are dropped.
#[must_use]
pub fn dragged_picture(data: &web_sys::DataTransfer) -> Option<web_sys::DataTransferItem> {
    let items = data.items();
    (0..items.length())
        .filter_map(|at| items.get(at))
        .find(|item| kind_of(&MediaType::new(item.type_()), None) == Some(FileAccept::Picture))
}

/// The picker of the page that offers a file, by its media type or its name.
fn kind_of(media_type: &MediaType, file: Option<&web_sys::File>) -> Option<FileAccept> {
    let name = file.map(|file| file.name().to_lowercase());
    let kinds = [FileAccept::Picture, FileAccept::TextDocument];
    kinds.into_iter().find(|kind| {
        kind.as_attr().split(',').any(|offer| {
            let named = |name: &String| offer.starts_with('.') && name.ends_with(offer);
            media_type.as_str().eq_ignore_ascii_case(offer) || name.as_ref().is_some_and(named)
        })
    })
}
