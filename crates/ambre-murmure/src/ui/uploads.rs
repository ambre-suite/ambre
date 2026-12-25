//! The files a draft carries while they upload, and once they did
//! (`specs/5-Murmure/features/ambre-spec-murmure-attachments.md`).
//!
//! The view asks the Logic thread to upload each file, and hands its request
//! here. A file joins the draft only once the relay answered its upload
//! (`MURMURE-132`). A failed upload adds nothing, and the page tells the user
//! (`MURMURE-133`). A draft never sends while one of its files still uploads.

use ambre_core::Validated;
use ambre_core::index::{Axis, Len, Pos};
use std::collections::HashMap;

use crate::message::Attachment;
use ambre_bus::{ContentHash, MediaType, Octets, Request};
use ambre_client_core::ExportFilename;
use ambre_core::Count;
use ambre_core::Seq;
use ambre_core::{Byte, KnownMediaType};

use crate::ui::composer::DraftOf;
use crate::ui::drafts::DraftShelf;

/// The place of a file among the uploaded files of one draft, counted
/// from zero in the order they landed.
#[derive(PartialEq, Eq)]
pub enum UploadFile {}

impl Axis for UploadFile {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("File");
}

/// A file the member dropped or pasted on the composer, as the page read it.
///
/// `Debug` prints the length of the name alone, and the bytes print their
/// length too: both are plaintext the member chose.
#[derive(Clone, PartialEq, Eq)]
pub struct PickedFile {
    pub name: String,
    /// The type the browser named, empty when it named none.
    pub media_type: MediaType,
    pub data: Result<ambre_core::Payload<ambre_core::MediaBytes>, Unread>,
}

/// Why the page read no byte of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The file passes [`FILE_MAX`], so its bytes never enter the page.
    TooLarge,
    /// The browser refused the read: a folder, or a file gone since.
    Refused,
}

/// The largest file an attach reads (`ambre-spec-budgets.md section 6`): the
/// bound the relay puts on a blob when its operator sets none.
pub const FILE_MAX: Count<Octets> = Count::<Octets>::new(100 * 1024 * 1024);

/// The warning that names a file no draft carries, and why.
pub fn refused(name: &str, reason: &str) -> String {
    ambre_commands::trf!(
        "{name} could not be attached: {reason}",
        name = name,
        reason = reason
    )
}

impl std::fmt::Debug for PickedFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickedFile")
            .field("name", &Len::<Byte>::of(self.name.len()))
            .field("media_type", &self.media_type)
            .field("data", &self.data)
            .finish()
    }
}

/// A size as a reader reads it: "512 B", "2 KB", "3.4 MB".
pub fn size_label(size: Count<Octets>) -> String {
    const KB: Count<Octets> = Count::<Octets>::new(1024);
    const MB: Count<Octets> = Count::<Octets>::new(1024 * 1024);
    // Kilobytes round up, so the unit follows the rounded size: a size short
    // of a megabyte by less than a kilobyte reads in megabytes.
    let kilobytes = size.get().div_ceil(KB.get());
    let rounded = Count::<Octets>::new(kilobytes.saturating_mul(KB.get()));
    match size {
        size if size < KB => ambre_commands::trf!("{bytes} B", bytes = size.get()),
        _ if rounded < MB => ambre_commands::trf!("{kilobytes} KB", kilobytes = kilobytes),
        size => ambre_commands::trf!(
            "{megabytes} MB",
            megabytes = format!("{:.1}", size.get() as f64 / MB.get() as f64)
                .replace('.', ambre_commands::tr!(ctxt = "decimal mark", "."))
        ),
    }
}

/// The type a file falls back to when the browser names none.
const UNKNOWN_TYPE: KnownMediaType = KnownMediaType::OctetStream;

impl PickedFile {
    /// The type the attachment records.
    pub fn media_type(&self) -> MediaType {
        match self.media_type.as_str().trim() {
            "" => UNKNOWN_TYPE.media_type(),
            named => MediaType::new(named.to_owned()),
        }
    }
}

/// The types a click opens in a tab of their own. Every other file saves.
/// A blob address runs in the page's origin. So a type that carries script,
/// such as SVG or HTML, never opens: it would run in another's session.
const OPENS: [KnownMediaType; 5] = [
    KnownMediaType::Png,
    KnownMediaType::Jpeg,
    KnownMediaType::Gif,
    KnownMediaType::Webp,
    KnownMediaType::Avif,
];

/// The type a file of `media_type` opens under in a tab, `None` when it
/// saves as a plain stream of bytes.
pub fn opens_as(media_type: &MediaType) -> Option<KnownMediaType> {
    KnownMediaType::of(media_type).filter(|known| OPENS.contains(known))
}

/// The stem a fetched file saves under when its name leaves nothing.
const FALLBACK_STEM: &str = "attachment";

/// The name a fetched file saves under. The sender's file system gave the
/// name, so it is another user's input. It loses every path step and every
/// character a host refuses, and fits the bound (`DOCFILE-019`,
/// `DOCFILE-020`).
pub fn download_name(file: &Attachment) -> ExportFilename {
    ExportFilename::from_received(&file.name, FALLBACK_STEM)
}

/// A file whose upload the relay has not answered yet.
///
/// `Debug` prints the length of the name alone: the member named the file.
#[derive(Clone)]
struct Pending {
    of: DraftOf,
    name: String,
    media_type: MediaType,
    size: Count<Octets>,
}

impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pending")
            .field("of", &self.of)
            .field("name", &Len::<Byte>::of(self.name.len()))
            .field("media_type", &self.media_type)
            .field("size", &self.size)
            .finish()
    }
}

/// What an answer did to the draft it belonged to.
///
/// `Debug` prints the length of a failed file's name alone.
#[derive(Clone, PartialEq, Eq)]
pub enum Uploaded {
    /// The file joined the draft.
    Ready(DraftOf),
    /// The upload failed, so the draft carries nothing of it. The view tells
    /// the user, naming the file.
    Failed { of: DraftOf, name: String },
}

impl std::fmt::Debug for Uploaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ready(of) => f.debug_tuple("Ready").field(of).finish(),
            Self::Failed { of, name } => f
                .debug_struct("Failed")
                .field("of", of)
                .field("name", &Len::<Byte>::of(name.len()))
                .finish(),
        }
    }
}

/// The uploads of every draft, keyed by the request that carries each.
///
/// `Debug` counts the files uploaded: each attachment names its file.
#[derive(Default)]
pub struct Uploads {
    pending: HashMap<Seq<Request>, Pending>,
    ready: HashMap<DraftOf, Vec<Attachment>>,
}

impl std::fmt::Debug for Uploads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ready: usize = self.ready.values().map(Vec::len).sum();
        f.debug_struct("Uploads")
            .field("pending", &self.pending)
            .field("ready", &ready)
            .finish()
    }
}

impl Uploads {
    /// Hold the upload request `id` for a file of the draft `of`, of a
    /// channel or of a thread (`MURMURE-856`). A blank name refuses it.
    pub fn begin(
        &mut self,
        id: Seq<Request>,
        of: DraftOf,
        name: String,
        media_type: MediaType,
        size: Count<Octets>,
    ) -> bool {
        if name.trim().is_empty() {
            return false;
        }
        self.pending.insert(
            id,
            Pending {
                of,
                name,
                media_type,
                size,
            },
        );
        true
    }

    /// The relay stored the file of `id` under `content_hash`, which its
    /// reader already checked. `None` for a request this model never held.
    pub fn uploaded(
        &mut self,
        id: Seq<Request>,
        content_hash: &Validated<ContentHash>,
    ) -> Option<Uploaded> {
        let pending = self.pending.remove(&id)?;
        self.ready.entry(pending.of).or_default().push(Attachment {
            media_ref: content_hash.clone(),
            name: pending.name,
            media_type: pending.media_type,
            size: pending.size,
        });
        Some(Uploaded::Ready(pending.of))
    }

    /// The upload of `id` failed. `None` for a request this model never held.
    pub fn failed(&mut self, id: Seq<Request>) -> Option<Uploaded> {
        let pending = self.pending.remove(&id)?;
        Some(Uploaded::Failed {
            of: pending.of,
            name: pending.name,
        })
    }

    /// A file of the draft `of` still uploads, so the draft does not send.
    pub fn busy(&self, of: DraftOf) -> bool {
        self.pending.values().any(|pending| pending.of == of)
    }

    /// The files the draft `of` carries, in the order they uploaded.
    pub fn ready(&self, of: DraftOf) -> &[Attachment] {
        self.ready.get(&of).map_or(&[], Vec::as_slice)
    }

    /// The names of the files of the draft `of` that still upload, in the
    /// order they were asked.
    pub fn uploading(&self, of: DraftOf) -> Vec<&str> {
        let mut pending: Vec<(&Seq<Request>, &Pending)> = self
            .pending
            .iter()
            .filter(|(_, pending)| pending.of == of)
            .collect();
        pending.sort_by_key(|(id, _)| **id);
        pending
            .into_iter()
            .map(|(_, pending)| pending.name.as_str())
            .collect()
    }

    /// Give the draft `of` back the files of a send its author cancelled
    /// (`MURMURE-558`).
    pub fn restore(&mut self, of: DraftOf, attachments: Vec<Attachment>) {
        if !attachments.is_empty() {
            self.ready.entry(of).or_default().extend(attachments);
        }
    }

    /// Take the file at `index` off the draft `of`. The relay keeps the blob
    /// until a delete of a message carrying it.
    pub fn remove(&mut self, of: DraftOf, index: Pos<UploadFile>) {
        if let Some(files) = self.ready.get_mut(&of)
            && let Some(index) = index.to_index().filter(|&index| index < files.len())
        {
            files.remove(index);
        }
    }

    /// Every draft that held a file, with the files it holds now.
    pub(crate) fn drafts(&self) -> impl Iterator<Item = (DraftOf, &[Attachment])> {
        self.ready.iter().map(|(of, files)| (*of, files.as_slice()))
    }

    /// Give the draft `of` the files `shelf` kept, once: a draft that held a
    /// file since it was last sent keeps its own (`MURMURE-931`).
    pub(crate) fn unshelve(&mut self, of: DraftOf, shelf: &DraftShelf) {
        if !self.ready.contains_key(&of) {
            self.restore(of, shelf.files(of));
        }
    }

    /// Drop the files of each draft `lost` names, and those on their way.
    pub(crate) fn forget(&mut self, lost: impl Fn(&DraftOf) -> bool) {
        self.ready.retain(|of, _| !lost(of));
        self.pending.retain(|_, pending| !lost(&pending.of));
    }

    /// The files leave with the draft that sends them.
    pub(crate) fn take(&mut self, of: DraftOf) -> Vec<Attachment> {
        self.ready.remove(&of).unwrap_or_default()
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "uploads_tests.rs"]
mod tests;
