//! The pictures of a copy and of a paste
//! (`features/ambre-spec-prose-clipboard.md`).
//!
//! The address of a picture is keyed by its document, so another one cannot
//! read what it names. A copy therefore carries the file of each picture too,
//! once it is fetched, and another document stores it as its own.

use super::blocks::{clip_picture, copied};
use super::commands::Place;
use crate::logic::ProseState;
use crate::logic::document::{self, picture};
use crate::logic::interop::{form_align, image_align};
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::logic::pictures::Distinct;
use crate::message::{
    BlockId, DisplaySize, DocChar, LeftOut, MediaRequest, ProseCommand, ProseError, ProseEvent,
    ProseRefusal, RefusedAction,
};
use ambre_bus::rest::{Request, RestEvent};
use ambre_core::index::{IdxVec, Len, Pos};
use ambre_core::{ContentHash, Count, Doc, Image, MediaBytes, Payload, Px, Seq, Size, Validated};
use ambre_prose_form::clip::{ClipBlock, ClipCell, ClipFile, ClipItem, ClipKind, ClipPicture};
use loro::cursor::Cursor;
use loro::{TreeID, TreeParentId};

/// The most bytes of stored files one copy carries
/// (`ambre-spec-budgets.md section 6`). The page encodes the copy in base64 on
/// its own thread, and another tab reads no private bytes past twice this.
const COPIED_FILES_MAX: Len<ambre_core::Byte> = Len::<ambre_core::Byte>::new(16 * 1024 * 1024);

/// The most distinct pictures one paste stores
/// (`ambre-spec-budgets.md section 6`). Each one is a request to the relay,
/// and any page writes what a paste reads.
const PASTED_PICTURES_MAX: Len<Distinct> = Len::<Distinct>::new(256);

/// A copy answered with no file yet. It lives outside the document, which may
/// close before the files come (`PROSE-UI-522`).
pub struct PictureCopy {
    ticket: ambre_bus::CopyTicket,
    blocks: Vec<ClipBlock>,
    /// The files still to fetch, the next one last.
    owed: Vec<Validated<ContentHash>>,
    /// The bytes of the files that came.
    held: Len<ambre_core::Byte>,
}

impl PictureCopy {
    /// The address of the next file to fetch, `None` once each was. One file
    /// is on its way at a time, so a copy never holds more than its bound.
    #[must_use]
    pub fn next_file(&self) -> Option<&Validated<ContentHash>> {
        self.owed.last()
    }

    /// Take the file [`Self::next_file`] names, `None` when it did not come.
    /// The first picture that shows it carries it for the others. A file that
    /// passes [`COPIED_FILES_MAX`] stays out, and so does each one after it
    /// (`PROSE-UI-526`).
    pub fn take_file(&mut self, file: Option<Payload<MediaBytes>>) {
        let (Some(address), Some(file)) = (self.owed.pop(), file) else {
            return;
        };
        let held = self.held + Len::<ambre_core::Byte>::of(file.as_bytes().len());
        if held > COPIED_FILES_MAX {
            self.set_file(&address, ClipFile::TooLarge);
            for address in std::mem::take(&mut self.owed) {
                self.set_file(&address, ClipFile::TooLarge);
            }
            return;
        }
        self.held = held;
        self.set_file(&address, ClipFile::Whole(file));
    }

    fn set_file(&mut self, address: &Validated<ContentHash>, file: ClipFile) {
        let first = self
            .blocks
            .iter_mut()
            .find_map(|block| match &mut block.kind {
                ClipKind::Picture(picture) if picture.address.as_ref() == Some(address) => {
                    Some(picture)
                }
                _ => None,
            });
        if let Some(picture) = first {
            picture.file = file;
        }
    }

    /// The answer of the copy, with the files that came. `None` when none
    /// did: the first answer stands.
    #[must_use]
    pub fn completed(self) -> Option<ProseEvent> {
        self.blocks
            .iter()
            .filter_map(clip_picture)
            .any(|picture| picture.file != ClipFile::Missing)
            .then(|| copied(self.ticket, self.blocks))
    }
}

/// A place in a text that follows the edits around it. No cursor stands for
/// a block of no text, which an end of a range covers whole.
type Held = (TreeID, Option<Cursor>);

/// A picture a paste stores before it writes.
struct Upload {
    /// The request that stores it, until it answers.
    request: Option<Seq<Request>>,
    shown: ambre_convert::Conversion,
    /// Its address in this document, once it is stored.
    address: Option<Validated<ContentHash>>,
}

/// A file of a paste, checked and stripped.
struct Checked {
    /// The address it had where it was copied, for the pictures that share it.
    copied_from: Option<Validated<ContentHash>>,
    file: Payload<MediaBytes>,
    shown: ambre_convert::Conversion,
    native: Size<Px<Image>>,
}

/// The pictures a paste could not take: how many, and why the last one.
#[derive(Default)]
struct Lost {
    count: Count<LeftOut>,
    why: Option<ProseRefusal>,
}

impl Lost {
    fn add(&mut self, why: ProseRefusal) {
        self.count = self.count.incremented();
        self.why = Some(why);
    }

    /// Tell the author what a paste that landed left out (`PROSE-UI-528`).
    fn report(&self, outcome: &mut ProseOutcome) {
        if outcome.update.is_some() && !self.count.is_zero() {
            outcome.display.push(ProseEvent::Error(ProseError::new(
                RefusedAction::Command(ProseCommand::PASTE_NAME),
                ProseRefusal::PicturesLeftOut(self.count),
            )));
        }
    }
}

/// A paste whose pictures wait for their address in this document.
pub(in crate::logic) struct PendingPaste {
    at: Held,
    /// The other end of the text the paste replaces.
    over: Option<Held>,
    /// The length of the text at the caret when the paste was asked for.
    len: Len<DocChar>,
    items: Vec<ClipItem>,
    /// The upload each picture of `items` waits for, in reading order, or
    /// `None` for one this document holds.
    slots: Vec<Option<Pos<Distinct>>>,
    uploads: IdxVec<Distinct, Upload>,
    lost: Lost,
}

/// Keep each picture of `items` that `keep` takes, in reading order, those of
/// the table cells with them.
fn retain_pictures(items: &mut Vec<ClipItem>, mut keep: impl FnMut(&mut ClipPicture) -> bool) {
    let mut stays = |block: &mut ClipBlock| match &mut block.kind {
        ClipKind::Picture(picture) => keep(picture),
        _ => true,
    };
    items.retain_mut(|item| match item {
        ClipItem::Block(block) => stays(block),
        ClipItem::Table(table) => {
            for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
                if let ClipCell::Own(blocks) = cell {
                    blocks.retain_mut(&mut stays);
                }
            }
            true
        }
    });
}

/// The display size of `asked`, a side the page did not state following
/// `native`.
fn display_size(
    asked: Size<Option<Px<Doc>>>,
    native: Option<Size<Px<Image>>>,
) -> Result<DisplaySize, ProseRefusal> {
    let whole = native.map(picture::display_of_native);
    let size = match (asked.width, asked.height, whole) {
        (Some(width), Some(height), _) => Some(Size::new(width, height)),
        (Some(width), None, Some(whole)) => {
            Some(Size::new(width, whole.height * (width / whole.width)))
        }
        (None, Some(height), Some(whole)) => {
            Some(Size::new(whole.width * (height / whole.height), height))
        }
        (_, _, whole) => whole,
    };
    size.and_then(|size| picture::clamp_display(size).ok())
        .ok_or(ProseRefusal::PictureWithoutArea)
}

/// The place in `files` of the file of `picture`, added when no other picture
/// has it. A page may write these bytes: they are held to what a file the
/// author chose is held to (`PROSE-FEAT-314`, `PROSE-FEAT-326`).
fn file_of(
    files: &mut IdxVec<Distinct, Checked>,
    picture: &mut ClipPicture,
) -> Result<Pos<Distinct>, ProseRefusal> {
    let known = |files: &IdxVec<Distinct, Checked>, same: &dyn Fn(&Checked) -> bool| {
        files
            .iter_enumerated()
            .find(|(_, known)| same(known))
            .map(|(place, _)| place)
    };
    let file = match std::mem::take(&mut picture.file) {
        ClipFile::Whole(file) => file,
        ClipFile::TooLarge => return Err(ProseRefusal::CopiedPictureTooLarge),
        // The first picture of that address carried the file for this one.
        ClipFile::Missing => {
            return known(files, &|known| {
                known.copied_from.is_some() && known.copied_from == picture.address
            })
            .ok_or(match picture.address {
                Some(_) => ProseRefusal::PictureOfAnotherDocument,
                // A page names an address the paste never reads: a fetch would
                // tell its host who pastes, and when (`PROSE-UI-533`).
                None => ProseRefusal::PictureAtAnAddress,
            });
        }
    };
    let unreadable = |_| ProseRefusal::PictureUnreadable;
    let file = picture::stripped(&file).map_err(unreadable)?;
    if let Some(place) = known(files, &|known| known.file == file) {
        return Ok(place);
    }
    if files.len() >= PASTED_PICTURES_MAX {
        return Err(ProseRefusal::CopiedPictureTooLarge);
    }
    Ok(files.push(Checked {
        copied_from: picture.address.clone(),
        native: picture::native_size(&file).map_err(unreadable)?,
        shown: picture::decode(file.clone()).map_err(unreadable)?,
        file,
    }))
}

impl ProseState {
    /// The picture `id` as a copy carries it, its file aside. `None` for any
    /// other block.
    pub(super) fn copied_picture(&self, id: &TreeID) -> Option<ClipBlock> {
        let record = self.image_record(id)?;
        Some(ClipBlock {
            kind: ClipKind::Picture(Box::new(ClipPicture {
                document: self.document,
                address: Some(record.address?),
                alt: record.alt,
                caption: record.caption,
                size: Size::new(Some(record.size.width), Some(record.size.height)),
                align: form_align(record.align),
                file: ClipFile::Missing,
            })),
            runs: Vec::new(),
        })
    }

    /// The payload of the picture `block`. It writes nothing. The answer
    /// leaves at once, and once more when the file is fetched.
    ///
    /// A picture a peer removed meanwhile answers an empty payload beside the
    /// refusal, since the host refuses each paste until a copy is answered.
    pub(in crate::logic) fn copy_picture(
        &mut self,
        ticket: ambre_bus::CopyTicket,
        block: BlockId,
    ) -> ProseOutcome {
        if let Some(copied) = self.copied_picture(&tree_id(block)) {
            return self.answer_copy(ticket, vec![copied]);
        }
        let mut refused = Self::err_no_block(&tree_id(block));
        refused.display.push(ProseEvent::Clipboard {
            ticket,
            text: String::new(),
            html: String::new(),
            payload: Payload::default(),
        });
        refused
    }

    /// Answer the copy of `blocks`, and owe the fetch of each file they show.
    pub(super) fn answer_copy(
        &mut self,
        ticket: ambre_bus::CopyTicket,
        blocks: Vec<ClipBlock>,
    ) -> ProseOutcome {
        let mut owed: Vec<_> = blocks
            .iter()
            .filter_map(|block| clip_picture(block)?.address.clone())
            .collect();
        owed.sort_unstable();
        owed.dedup();
        if !owed.is_empty() {
            self.copied = Some(PictureCopy {
                ticket,
                blocks: blocks.clone(),
                owed,
                held: Len::<ambre_core::Byte>::ZERO,
            });
        }
        ProseOutcome::display_only(vec![copied(ticket, blocks)])
    }

    /// The copy that waits for its files, once, for the Logic dispatcher.
    pub fn take_copied_pictures(&mut self) -> Option<PictureCopy> {
        self.copied.take()
    }

    /// Paste `items` at `at`, over the text up to `over`. They land at once
    /// when this document holds each picture. Otherwise the pictures are
    /// stored first, and nothing is written until then (`PROSE-UI-521`), so
    /// the paste is one undo item.
    ///
    /// A picture that cannot be stored is left out, and the author is told
    /// (`PROSE-UI-528`). A paste of nothing else is refused.
    pub(super) fn paste_passage(
        &mut self,
        at: Place,
        over: Option<Place>,
        mut items: Vec<ClipItem>,
    ) -> ProseOutcome {
        let mut files = IdxVec::<Distinct, Checked>::new();
        let mut slots = Vec::new();
        let mut lost = Lost::default();
        let aside = document::is_aside(&document::blocks(&self.doc), &at.0);
        let mut refused = false;
        retain_pictures(&mut items, |picture| {
            refused |= aside;
            if refused {
                return true;
            }
            let here = picture.address.is_some() && picture.document == self.document;
            let slot = if here {
                Ok(None)
            } else {
                file_of(&mut files, picture).map(Some)
            };
            let sized = slot.and_then(|slot| {
                let native = slot
                    .and_then(|slot| files.get(slot))
                    .map(|file| file.native);
                Ok((slot, display_size(picture.size, native)?))
            });
            match sized {
                Ok((slot, size)) => {
                    picture.size = Size::new(Some(size.width), Some(size.height));
                    slots.push(slot);
                    true
                }
                Err(why) => {
                    lost.add(why);
                    false
                }
            }
        });
        // A band or a note holds no picture, so nothing is stored for one.
        if refused {
            return Self::err_nesting();
        }
        if let (true, Some(why)) = (items.is_empty(), &lost.why) {
            return ProseOutcome::refused(why.clone());
        }
        if files.is_empty() {
            let mut outcome = self.land_passage(at, over, items);
            lost.report(&mut outcome);
            return outcome;
        }
        let hold = |(id, pos): Place| -> Option<Held> {
            let cursor = self.cursor_at(&id, pos);
            (cursor.is_some() || self.covers_whole(&id)).then_some((id, cursor))
        };
        let (held, over) = match (hold(at), over.map(hold)) {
            (Some(held), None) => (held, None),
            (Some(held), Some(Some(over))) => (held, Some(over)),
            _ => return Self::err_no_block(&at.0),
        };
        let mut uploads = IdxVec::<Distinct, Upload>::new();
        for file in files {
            let id = ambre_bus::next_request();
            uploads.push(Upload {
                request: Some(id),
                shown: file.shown,
                address: None,
            });
            self.media_outbox.push(MediaRequest::Upload {
                id,
                data: file.file,
            });
        }
        self.pasting.push(PendingPaste {
            len: self.text_len(&at.0),
            at: held,
            over,
            items,
            slots,
            uploads,
            lost,
        });
        ProseOutcome::nothing()
    }

    /// Whether `id` is a live block of no text, which an end of a range
    /// covers whole.
    fn covers_whole(&self, id: &TreeID) -> bool {
        document::block_type_of(&document::blocks(&self.doc), id)
            .is_some_and(|kind| !kind.has_body())
    }

    fn text_len(&self, id: &TreeID) -> Len<DocChar> {
        self.body_of(id).map_or(Len::<DocChar>::ZERO, |body| {
            Len::<DocChar>::of(body.len_unicode())
        })
    }

    /// The answer to the upload of a pasted picture, `None` for another
    /// request. The paste lands once each of its uploads answered.
    pub(in crate::logic) fn paste_answered(
        &mut self,
        id: Seq<Request>,
        answer: Option<&RestEvent>,
    ) -> Option<ProseOutcome> {
        let place = self.pasting.iter_mut().position(|paste| {
            let upload = paste
                .uploads
                .iter_mut()
                .find(|upload| upload.request == Some(id));
            let Some(upload) = upload else {
                return false;
            };
            upload.request = None;
            if let Some(RestEvent::MediaUploaded { content_hash, .. }) = answer {
                upload.address = Some(content_hash.clone());
            }
            true
        })?;
        let waits = self
            .pasting
            .get(place)?
            .uploads
            .iter()
            .any(|upload| upload.request.is_some());
        if waits {
            return Some(ProseOutcome::nothing());
        }
        let paste = self.pasting.remove(place);
        // No command carries this write, so a running conversion lands here
        // (`PROSE-IO-100`).
        let landed = self.land_conversion();
        let outcome = self.land_stored(paste).named(ProseCommand::PASTE_NAME);
        Some(self.carry_landed(landed, outcome))
    }

    /// Write a paste whose uploads each answered. A picture that was not
    /// stored is left out.
    fn land_stored(&mut self, paste: PendingPaste) -> ProseOutcome {
        let PendingPaste {
            at,
            over,
            len,
            mut items,
            slots,
            uploads,
            mut lost,
        } = paste;
        let mut slots = slots.into_iter();
        retain_pictures(&mut items, |picture| {
            let Some(Some(slot)) = slots.next() else {
                return true;
            };
            picture.address = uploads.get(slot).and_then(|upload| upload.address.clone());
            if picture.address.is_none() {
                lost.add(ProseRefusal::PictureNotStored);
            }
            picture.address.is_some()
        });
        if let (true, Some(why)) = (items.is_empty(), &lost.why) {
            return ProseOutcome::refused(why.clone());
        }
        // The author may have moved on while the pictures were stored. The
        // caret then stays where the author is (`PROSE-UI-529`).
        let stayed = self.text_len(&at.0) == len
            && self.caret.is_none_or(|caret| {
                caret == at.0
                    || at.1.is_none()
                    || over
                        .as_ref()
                        .is_some_and(|over| caret == over.0 || over.1.is_none())
            });
        let place = |(id, cursor): Held| match cursor {
            Some(cursor) => Some((id, self.place_of(block_id(id), &cursor)?)),
            None => self.covers_whole(&id).then_some((id, Pos::<DocChar>::ZERO)),
        };
        let mut outcome = match (place(at), over.map(place)) {
            (Some(at), None) => self.land_passage(at, None, items),
            (Some(at), Some(Some(over))) => self.land_passage(at, Some(over), items),
            _ => return ProseOutcome::refused(ProseRefusal::PasteTargetGone),
        };
        if outcome.update.is_none() {
            return outcome;
        }
        if !stayed {
            outcome
                .display
                .retain(|event| !matches!(event, ProseEvent::CaretPlaced { .. }));
        }
        for Upload { shown, address, .. } in uploads {
            if let Some(address) = address {
                self.ask_decode(&address, shown);
                outcome.display.push(self.picture_state(&address));
            }
        }
        lost.report(&mut outcome);
        self.report_history(&mut outcome);
        outcome
    }

    /// Write a picture whose address this document can read, alone. A picture
    /// is a child of the root, so it lands after the root block that holds
    /// `at`. At the start of a text of the root it lands before it, where a
    /// cut from there took it.
    pub(super) fn write_picture(&mut self, at: Place, picture: &ClipPicture) -> ProseOutcome {
        let Some(body) = self.body_of(&at.0) else {
            return Self::err_no_block(&at.0);
        };
        let root = self.root_of(at.0);
        let before = root == at.0 && at.1 == Pos::<DocChar>::ZERO && body.len_unicode() > 0;
        match self.place_picture(root, (!before).then_some(root), picture) {
            Ok(_) => self.commit_with(Vec::new()),
            Err(refused) => refused,
        }
    }

    /// The root block that holds `id`.
    pub(super) fn root_of(&self, id: TreeID) -> TreeID {
        let tree = document::blocks(&self.doc);
        let mut root = id;
        while let Some(TreeParentId::Node(parent)) = tree.parent(root) {
            root = parent;
        }
        root
    }

    /// Write `picture` after `previous`, or before `target` when none. The
    /// bytes may come from a crafted page, so each value is checked again.
    pub(super) fn place_picture(
        &mut self,
        target: TreeID,
        previous: Option<TreeID>,
        picture: &ClipPicture,
    ) -> Result<TreeID, ProseOutcome> {
        let Some(address) = &picture.address else {
            return Err(ProseOutcome::refused(ProseRefusal::PictureNotStored));
        };
        let size = display_size(picture.size, None).map_err(ProseOutcome::refused)?;
        let id = self.write_imported_image(
            None,
            Some(previous.unwrap_or(target)),
            address,
            (&picture.alt, &picture.caption),
            size,
            image_align(picture.align),
        )?;
        if previous.is_none() {
            document::blocks(&self.doc)
                .mov_before(id, target)
                .map_err(Self::err_write)?;
        }
        Ok(id)
    }
}

/// The unit tests of the `picture` module.
#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
