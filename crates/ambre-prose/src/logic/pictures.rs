//! The picture commands, and the answers of the media flow
//! (`features/ambre-spec-prose-images.md section 3`).
//!
//! A picture block holds an address and a display size. The bytes travel
//! through the Sync worker: Prose mints a request, the Logic dispatcher
//! lowers it, and the answer comes back here by its id. Nothing here makes a
//! network call or names a key (`PROSE-025`).

use std::collections::HashMap;
use std::sync::Arc;

use ambre_bus::RestEvent;
use ambre_bus::rest::Request;
use ambre_core::index::{Axis, Pos};
use ambre_core::{AltText, Caption, ContentHash, MediaBytes, Payload, Seq, Validated};
use loro::{LoroValue, TreeID};

use super::ProseState;
use crate::logic::document::picture::{self, ImageRecord, Want};
use crate::logic::document::{self, AttrKey};
use crate::logic::outcome::{ProseOutcome, block_id};
use crate::message::{
    AspectLock, BlockType, DecodedPicture, DisplaySize, ImageAlign, MediaFailure, MediaRequest,
    ProseCommand, ProseError, ProseRefusal, RefusedAction,
};
use crate::message::{BlockId, ProseEvent};

/// A picture chosen from a file, stored through the media flow, and written
/// once its address comes back (`PROSE-FEAT-316`).
pub(super) struct PendingInsert {
    parent_id: Option<TreeID>,
    after_id: Option<TreeID>,
    alt: Validated<AltText>,
    size: DisplaySize,
    /// The decode the converter thread runs once the address came back. The
    /// block shows the placeholder until then (`PROSE-FEAT-330`).
    shown: ambre_convert::Conversion,
}

/// What a request in flight waits for.
pub(super) enum InFlight {
    /// The bytes of an address the view shows.
    Shown(Validated<ContentHash>),
    /// The address of a picture chosen from a file.
    Insert(Box<PendingInsert>),
    /// The address of a picture of an import (`PROSE-FEAT-319`).
    Import,
    /// The bytes of a picture of an export (`PROSE-IO-007`).
    Export,
}

/// The index space of the distinct pictures an import uploads: one place
/// per upload, however many pictures of the file share its bytes.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Distinct {}

impl Axis for Distinct {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Distinct");
}

/// An import whose pictures are being stored. Nothing is written until
/// every upload answered, so the file lands whole (`PROSE-IO-011`).
pub(super) struct Uploading {
    ir: Box<crate::logic::interop::ProseIr>,
    report: crate::message::ConversionReport,
    now: ambre_core::Instant<ambre_core::Authored>,
    /// The distinct picture each upload stores, by its request.
    outstanding: HashMap<Seq<Request>, Pos<Distinct>>,
    /// The distinct picture of each picture of the form, in the order of
    /// the walk, or `None` for one with no bytes to store. The form gave its
    /// bytes up to the upload, so the answer maps an address by its place.
    slots: Vec<Option<Pos<Distinct>>>,
    /// The address each distinct picture got, by its place among them.
    /// `None` until its upload answers, and for good when it failed.
    addresses: ambre_core::index::IdxVec<Distinct, Option<Validated<ContentHash>>>,
}

/// An export whose pictures are being fetched. The walk starts once every
/// download answered, on the document as it stands then
/// (`PROSE-IO-040`, `PROSE-IO-105`).
pub(super) struct Fetching {
    format: crate::message::ExportFormat,
    outstanding: HashMap<Seq<Request>, Validated<ContentHash>>,
    fetched: HashMap<Validated<ContentHash>, Payload<MediaBytes>>,
    /// The bytes `fetched` holds, held under [`EXPORT_BYTES_CAP`].
    held: ambre_core::Count<ambre_core::Octets>,
}

/// A conversion whose media answered while another conversion ran.
pub(super) enum Queued {
    Import {
        ir: Box<crate::logic::interop::ProseIr>,
        report: crate::message::ConversionReport,
        now: ambre_core::Instant<ambre_core::Authored>,
    },
    Export {
        format: crate::message::ExportFormat,
        fetched: HashMap<Validated<ContentHash>, Payload<MediaBytes>>,
    },
}

/// The encoded picture bytes one export holds (`PROSE-IO-106`,
/// `ambre-spec-budgets.md section 6`). A picture past it goes out as a
/// placeholder and a line of the report.
pub(super) const EXPORT_BYTES_CAP: ambre_core::Count<ambre_core::Octets> =
    ambre_core::Count::new(32 * 1024 * 1024);

/// Whether an export that holds `held` bytes of pictures takes `more`
/// within [`EXPORT_BYTES_CAP`] (`PROSE-IO-106`).
fn admits(
    held: ambre_core::Count<ambre_core::Octets>,
    more: ambre_core::Count<ambre_core::Octets>,
) -> bool {
    held.plus(more) <= EXPORT_BYTES_CAP
}

/// Each picture of `ir` that carries bytes, in a walk of the blocks in
/// document order, the nested ones included.
fn images_of(ir: &mut crate::logic::interop::ProseIr) -> Vec<&mut ambre_prose_form::IrImage> {
    use crate::logic::interop::IrBlock;
    fn walk<'a>(blocks: &'a mut [IrBlock], out: &mut Vec<&'a mut ambre_prose_form::IrImage>) {
        for block in blocks {
            match block {
                IrBlock::Image(image) => out.push(image),
                IrBlock::ListItem { children, .. } => walk(children, out),
                IrBlock::Table { rows, .. } => {
                    for cell in rows.iter_mut().flat_map(|row| row.cells.iter_mut()) {
                        walk(&mut cell.blocks, out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&mut ir.blocks, &mut out);
    out
}

impl ProseState {
    // -- the commands ------------------------------------------------------

    /// Write one picture block at a place in the tree (`PROSE-FEAT-210`).
    /// The nesting table puts a picture at the root alone, so any other
    /// parent is refused (`PROSE-FEAT-052`, `PROSE-FEAT-211`).
    pub(super) fn insert_image(
        &mut self,
        parent_id: Option<TreeID>,
        after_id: Option<TreeID>,
        address: &Validated<ContentHash>,
        alt: &Validated<AltText>,
        size: DisplaySize,
    ) -> ProseOutcome {
        let Ok(size) = picture::clamp_display(size) else {
            return ProseOutcome::refused(ProseRefusal::PictureWithoutArea);
        };
        match self.write_image(parent_id, after_id, address, alt, size) {
            Ok(_) => self.commit_with(Vec::new()),
            Err(refused) => refused,
        }
    }

    /// Mint the block and write its record, without the commit.
    fn write_image(
        &mut self,
        parent_id: Option<TreeID>,
        after_id: Option<TreeID>,
        address: &Validated<ContentHash>,
        alt: &Validated<AltText>,
        size: DisplaySize,
    ) -> Result<TreeID, ProseOutcome> {
        let id = self.mint_placed(parent_id, after_id, BlockType::Image)?;
        let tree = document::blocks(&self.doc);
        let attrs = document::node_of(&tree, &id).and_then(|node| document::attrs_at(&node));
        let Some(attrs) = attrs else {
            return Err(Self::err_write(document::WriteError::Refused(
                document::RefusalCause::AttrMapRefused,
            )));
        };
        let written = attrs
            .insert(AttrKey::ContentHash, address.as_str())
            .and_then(|()| attrs.insert(AttrKey::ImageAlt, LoroValue::from(alt.as_str())))
            .and_then(|()| attrs.insert(AttrKey::ImageWidth, side(size.width)))
            .and_then(|()| attrs.insert(AttrKey::ImageHeight, side(size.height)))
            .and_then(|()| {
                attrs.insert(
                    AttrKey::ImageAlign,
                    LoroValue::I64(i64::from(ImageAlign::Block.byte())),
                )
            });
        written.map(|()| id).map_err(Self::err_write)
    }

    /// Write a picture an import carries, its texts and alignment with it.
    /// The commit is the import's own.
    pub(super) fn write_imported_image(
        &mut self,
        parent_id: Option<TreeID>,
        after_id: Option<TreeID>,
        address: &Validated<ContentHash>,
        (alt, caption): (&Validated<AltText>, &Validated<Caption>),
        size: DisplaySize,
        align: ImageAlign,
    ) -> Result<TreeID, ProseOutcome> {
        let id = self.write_image(parent_id, after_id, address, alt, size)?;
        let tree = document::blocks(&self.doc);
        let attrs = document::node_of(&tree, &id).and_then(|node| document::attrs_at(&node));
        let written = attrs.map(|attrs| {
            attrs
                .insert(AttrKey::ImageCaption, LoroValue::from(caption.as_str()))
                .and_then(|()| {
                    attrs.insert(AttrKey::ImageAlign, LoroValue::I64(i64::from(align.byte())))
                })
        });
        match written {
            Some(Ok(())) => Ok(id),
            Some(Err(e)) => Err(Self::err_write(e)),
            None => Err(Self::err_write(document::WriteError::Refused(
                document::RefusalCause::AttrMapRefused,
            ))),
        }
    }

    /// Check a file the reader chose, decode it, and store it through the
    /// media flow. The block is written when the address comes back
    /// (`PROSE-FEAT-316`). A file this build cannot read is refused before
    /// any byte leaves (`PROSE-FEAT-314`).
    pub(super) fn insert_image_file(
        &mut self,
        parent_id: Option<TreeID>,
        after_id: Option<TreeID>,
        data: &Payload<ambre_client_core::FileBytes>,
        alt: Validated<AltText>,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        // A gesture that names no place takes the caret's.
        let after_id = match (parent_id, after_id) {
            (None, None) => self.caret_root(&tree),
            (_, after_id) => after_id,
        };
        let Ok(parent) = super::blocks::landing_parent(&tree, parent_id, after_id) else {
            return Self::err_nesting();
        };
        if !document::nesting_allows(&tree, parent, BlockType::Image) {
            return Self::err_nesting();
        }
        let data: Payload<MediaBytes> = data.clone().into_role();
        let native = match picture::native_size(&data) {
            Ok(native) => native,
            Err(_) => return ProseOutcome::refused(ProseRefusal::PictureUnreadable),
        };
        // The location, the device and the dates the file carries never
        // leave: only the stripped bytes are stored (`PROSE-FEAT-326`).
        let Ok(stored) = picture::stripped(&data) else {
            return ProseOutcome::refused(ProseRefusal::PictureUnreadable);
        };
        let Ok(shown) = picture::decode(stored.clone()) else {
            return ProseOutcome::refused(ProseRefusal::PictureUnreadable);
        };
        let id = ambre_bus::next_request();
        self.in_flight.insert(
            id,
            InFlight::Insert(Box::new(PendingInsert {
                parent_id,
                after_id,
                alt,
                size: picture::display_of_native(native),
                shown,
            })),
        );
        self.media_outbox
            .push(MediaRequest::Upload { id, data: stored });
        ProseOutcome::nothing()
    }

    /// The root block the caret sits in, or the last root block when the
    /// caret names none this document holds.
    fn caret_root(&self, tree: &loro::LoroTree) -> Option<TreeID> {
        let mut at = self
            .caret
            .filter(|id| document::node_of(tree, id).is_some());
        while let Some(id) = at {
            match tree.parent(id) {
                Some(loro::TreeParentId::Node(parent)) => at = Some(parent),
                _ => break,
            }
        }
        at.filter(|id| !document::is_aside(tree, id))
            .or_else(|| document::roots(tree).last().copied())
    }

    /// Validate, clamp and write a display size (`PROSE-FEAT-058`,
    /// `PROSE-FEAT-059`, `PROSE-FEAT-213`). The address, the alignment and
    /// the texts are not touched (`PROSE-FEAT-216`).
    pub(super) fn resize_image(
        &mut self,
        id: &TreeID,
        asked: DisplaySize,
        lock: AspectLock,
    ) -> ProseOutcome {
        let Some(record) = self.image_record(id) else {
            return ProseOutcome::refused(ProseRefusal::NotAPicture(block_id(*id)));
        };
        let decoded = record
            .address
            .as_ref()
            .and_then(|address| self.pictures.decoded(address))
            .map(|picture| picture.size);
        let wanted = picture::locked_size(asked, record.size, lock, decoded);
        let Ok(size) = picture::clamp_display(wanted) else {
            return ProseOutcome::refused(ProseRefusal::PictureWithoutArea);
        };
        self.write_attrs(
            id,
            &[
                (AttrKey::ImageWidth, side(size.width)),
                (AttrKey::ImageHeight, side(size.height)),
            ],
        )
    }

    /// Store the alignment named, and nothing else (`PROSE-FEAT-217`,
    /// `PROSE-FEAT-218`).
    pub(super) fn set_image_align(&mut self, id: &TreeID, align: ImageAlign) -> ProseOutcome {
        if self.image_record(id).is_none() {
            return ProseOutcome::refused(ProseRefusal::NotAPicture(block_id(*id)));
        }
        self.write_attrs(
            id,
            &[(AttrKey::ImageAlign, LoroValue::I64(i64::from(align.byte())))],
        )
    }

    /// Store a text on the field it names, on that block alone
    /// (`PROSE-FEAT-219`, `PROSE-FEAT-220`).
    fn set_image_text(&mut self, id: &TreeID, field: (AttrKey, LoroValue)) -> ProseOutcome {
        if self.image_record(id).is_none() {
            return ProseOutcome::refused(ProseRefusal::NotAPicture(block_id(*id)));
        }
        self.write_attrs(id, &[field])
    }

    pub(super) fn set_image_alt(&mut self, id: &TreeID, alt: &Validated<AltText>) -> ProseOutcome {
        self.set_image_text(id, (AttrKey::ImageAlt, LoroValue::from(alt.as_str())))
    }

    pub(super) fn set_image_caption(
        &mut self,
        id: &TreeID,
        caption: &Validated<Caption>,
    ) -> ProseOutcome {
        self.set_image_text(
            id,
            (AttrKey::ImageCaption, LoroValue::from(caption.as_str())),
        )
    }

    /// Put the picture's address back to unasked and ask again
    /// (`PROSE-FEAT-221`). The document is not written, and no other address
    /// is touched (`PROSE-FEAT-222`).
    pub(super) fn retry_image_load(&mut self, id: &TreeID) -> ProseOutcome {
        let Some(address) = self.image_record(id).and_then(|record| record.address) else {
            return ProseOutcome::refused(ProseRefusal::NotAPicture(block_id(*id)));
        };
        self.pictures.forget(&address);
        self.want_picture(&address);
        ProseOutcome::display_only(vec![self.picture_state(&address)])
    }

    /// Write `fields` on the attribute map of `id`, then commit.
    fn write_attrs(&mut self, id: &TreeID, fields: &[(AttrKey, LoroValue)]) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let Some(attrs) = document::node_of(&tree, id).and_then(|node| document::attrs_at(&node))
        else {
            return Self::err_no_block(id);
        };
        for (key, value) in fields {
            if let Err(e) = attrs.insert(*key, value.clone()) {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// The record of the live picture block `id`.
    pub(super) fn image_record(&self, id: &TreeID) -> Option<ImageRecord> {
        picture::read_image(&document::blocks(&self.doc), id)
    }

    // -- the media flow ----------------------------------------------------

    /// The requests the media flow owes the Sync worker, drained. The Logic
    /// dispatcher lowers each one with the document's id.
    pub fn take_media_requests(&mut self) -> Vec<MediaRequest> {
        std::mem::take(&mut self.media_outbox)
    }

    /// Mark `address` painted, and ask for it when nothing holds it yet
    /// (`PROSE-FEAT-320`). A failed address is not asked again
    /// (`PROSE-FEAT-057`).
    pub(super) fn want_picture(&mut self, address: &Validated<ContentHash>) {
        if self.pictures.want(address) == Want::Fetch {
            let id = ambre_bus::next_request();
            self.in_flight.insert(id, InFlight::Shown(address.clone()));
            self.media_outbox.push(MediaRequest::Download {
                id,
                content_hash: address.clone(),
            });
        }
    }

    /// Ask for every picture the layout handed to the view carries.
    pub(super) fn want_pictures_of(&mut self, addresses: Vec<Validated<ContentHash>>) {
        for address in addresses {
            self.want_picture(&address);
        }
    }

    /// The event that tells the view what `address` shows now, naming every
    /// block that shows it (`PROSE-060`).
    pub(super) fn picture_state(&self, address: &Validated<ContentHash>) -> ProseEvent {
        ProseEvent::PictureState {
            content_hash: address.clone(),
            shown: self.pictures.shown(address),
            blocks: self.blocks_showing(address),
        }
    }

    /// The answer of a request this document made, or `None` when the id is
    /// not one of its own. A picture arriving writes nothing to the document
    /// (`PROSE-061`): only a picture chosen from a file writes its block.
    pub fn handle_media_event(&mut self, id: Seq<Request>, evt: RestEvent) -> Option<ProseOutcome> {
        if let Some(landed) = self.paste_answered(id, Some(&evt)) {
            return Some(landed);
        }
        let waiting = self.in_flight.remove(&id)?;
        Some(match (waiting, evt) {
            (InFlight::Shown(address), RestEvent::MediaDownloaded { data, .. }) => {
                self.picture_arrived(&address, data)
            }
            (InFlight::Insert(pending), RestEvent::MediaUploaded { content_hash, .. }) => {
                self.insert_uploaded(*pending, &content_hash)
            }
            (InFlight::Import, RestEvent::MediaUploaded { content_hash, .. }) => {
                self.import_answered(id, Some(content_hash))
            }
            (InFlight::Export, RestEvent::MediaDownloaded { data, .. }) => {
                self.export_answered(id, Some(data))
            }
            (InFlight::Import, _) => self.import_answered(id, None),
            (InFlight::Export, _) => self.export_answered(id, None),
            (InFlight::Shown(address), _) => {
                self.picture_failed(&address, MediaFailure::Unavailable)
            }
            (InFlight::Insert(_), _) => Self::upload_refused(),
        })
    }

    /// The failure of a request of this document, or `None` for another id.
    pub fn handle_media_error(&mut self, id: Seq<Request>) -> Option<ProseOutcome> {
        if let Some(refused) = self.paste_answered(id, None) {
            return Some(refused);
        }
        let waiting = self.in_flight.remove(&id)?;
        Some(match waiting {
            InFlight::Shown(address) => self.picture_failed(&address, MediaFailure::Unavailable),
            InFlight::Insert(_) => Self::upload_refused(),
            InFlight::Import => self.import_answered(id, None),
            InFlight::Export => self.export_answered(id, None),
        })
    }

    // -- an import's pictures ----------------------------------------------

    /// Store each distinct picture `ir` carries, then land the import once
    /// every address answered (`PROSE-FEAT-319`). A file with no picture
    /// lands now. An import already waiting is dropped for this one.
    pub(super) fn upload_pictures(
        &mut self,
        mut ir: crate::logic::interop::ProseIr,
        report: crate::message::ConversionReport,
        now: ambre_core::Instant<ambre_core::Authored>,
    ) -> ProseOutcome {
        let mut distinct: Vec<Payload<MediaBytes>> = Vec::new();
        let mut slots = Vec::new();
        for image in images_of(&mut ir) {
            // A picture is stored without its metadata, as one chosen from a
            // file is (`PROSE-FEAT-326`). One this client cannot strip is
            // neither a PNG nor a JPEG: nothing here could show it, so it is
            // left out and named. The form gives its bytes up here, so the
            // import holds one copy of each picture until its upload leaves.
            let stripped = image
                .bytes
                .take()
                .and_then(|bytes| picture::stripped(&bytes.data.into_role()).ok());
            slots.push(stripped.map(|data| {
                match distinct
                    .iter()
                    .position(|seen| seen.as_bytes() == data.as_bytes())
                {
                    Some(slot) => Pos::<Distinct>::from_usize(slot),
                    None => {
                        distinct.push(data);
                        Pos::<Distinct>::from_usize(distinct.len() - 1)
                    }
                }
            }));
        }
        if distinct.is_empty() {
            return self.land_import(ir, report, now);
        }
        let mut outstanding = HashMap::new();
        for (slot, data) in distinct.into_iter().enumerate() {
            let id = ambre_bus::next_request();
            outstanding.insert(id, Pos::<Distinct>::from_usize(slot));
            self.in_flight.insert(id, InFlight::Import);
            self.media_outbox.push(MediaRequest::Upload { id, data });
        }
        let count = outstanding.len();
        self.uploading = Some(Uploading {
            ir: Box::new(ir),
            report,
            now,
            outstanding,
            slots,
            addresses: (0..count).map(|_| None).collect(),
        });
        ProseOutcome::nothing()
    }

    /// One upload of the waiting import answered: its address, or `None`
    /// when it stored nothing. The last answer lands the import, each
    /// picture with the address of its bytes, and one whose upload failed
    /// left out and named (`PROSE-FEAT-319`).
    fn import_answered(
        &mut self,
        id: Seq<Request>,
        address: Option<Validated<ContentHash>>,
    ) -> ProseOutcome {
        let Some(uploading) = self.uploading.as_mut() else {
            return ProseOutcome::nothing();
        };
        let Some(slot) = uploading.outstanding.remove(&id) else {
            return ProseOutcome::nothing();
        };
        if let Some(held) = uploading.addresses.get_mut(slot) {
            *held = address;
        }
        if !uploading.outstanding.is_empty() {
            return ProseOutcome::nothing();
        }
        let Some(Uploading {
            mut ir,
            report,
            now,
            slots,
            addresses,
            ..
        }) = self.uploading.take()
        else {
            return ProseOutcome::nothing();
        };
        for (image, slot) in images_of(&mut ir).into_iter().zip(slots) {
            image.address = slot.and_then(|slot| addresses.get(slot).cloned().flatten());
        }
        self.start_or_queue(Queued::Import { ir, report, now })
    }

    // -- an export's pictures ----------------------------------------------

    /// Fetch every picture the document addresses, then start the export
    /// on what came back (`PROSE-IO-007`). A document with no picture starts
    /// now. An export already waiting is dropped for this one.
    pub(super) fn fetch_pictures(&mut self, format: crate::message::ExportFormat) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let mut addresses: Vec<Validated<ContentHash>> = tree
            .nodes()
            .iter()
            .filter(|id| document::node_of(&tree, id).is_some())
            .filter_map(|id| picture::read_image(&tree, id).and_then(|record| record.address))
            .collect();
        addresses.sort_unstable();
        addresses.dedup();
        if addresses.is_empty() {
            return self.start_or_queue(Queued::Export {
                format,
                fetched: HashMap::new(),
            });
        }
        let mut outstanding = HashMap::new();
        for address in addresses {
            let id = ambre_bus::next_request();
            self.in_flight.insert(id, InFlight::Export);
            self.media_outbox.push(MediaRequest::Download {
                id,
                content_hash: address.clone(),
            });
            outstanding.insert(id, address);
        }
        self.fetching = Some(Fetching {
            format,
            outstanding,
            fetched: HashMap::new(),
            held: ambre_core::Count::ZERO,
        });
        ProseOutcome::nothing()
    }

    /// One download of the waiting export answered: the bytes, or `None`
    /// when the media flow served none. A picture past the export's cap is
    /// let go. The last answer starts the export.
    fn export_answered(
        &mut self,
        id: Seq<Request>,
        data: Option<Payload<MediaBytes>>,
    ) -> ProseOutcome {
        let Some(fetching) = self.fetching.as_mut() else {
            return ProseOutcome::nothing();
        };
        let Some(address) = fetching.outstanding.remove(&id) else {
            return ProseOutcome::nothing();
        };
        if let Some(data) = data
            && admits(fetching.held, data.len())
        {
            fetching.held = fetching.held.plus(data.len());
            fetching.fetched.insert(address, data);
        }
        if !fetching.outstanding.is_empty() {
            return ProseOutcome::nothing();
        }
        let Some(Fetching {
            format, fetched, ..
        }) = self.fetching.take()
        else {
            return ProseOutcome::nothing();
        };
        self.start_or_queue(Queued::Export { format, fetched })
    }

    /// Start `next` now when no conversion runs, or after the one that does.
    pub(super) fn start_or_queue(&mut self, next: Queued) -> ProseOutcome {
        if self.conversion.is_some() {
            self.queued.push_back(next);
            return ProseOutcome::nothing();
        }
        self.start_queued(next)
    }

    /// Start a conversion whose media answered.
    pub(super) fn start_queued(&mut self, next: Queued) -> ProseOutcome {
        match next {
            Queued::Import { ir, report, now } => self.land_import(*ir, report, now),
            Queued::Export { format, fetched } => self.start_export_on(format, fetched),
        }
    }

    /// Hand the decode of the bytes of `address` to the converter thread.
    /// The picture waits for its answer (`PROSE-FEAT-330`). A blob whose
    /// header does not read fails for good (`PROSE-FEAT-057`).
    fn picture_arrived(
        &mut self,
        address: &Validated<ContentHash>,
        data: Payload<MediaBytes>,
    ) -> ProseOutcome {
        match picture::decode(data) {
            Ok(request) => {
                self.ask_decode(address, request);
                ProseOutcome::nothing()
            }
            Err(failure) => self.picture_failed(address, failure),
        }
    }

    /// Owe the converter thread the decode of `address`. The address
    /// stays in flight, so the cache never evicts it, and the view shows the
    /// placeholder (`PROSE-FEAT-055`).
    pub(super) fn ask_decode(
        &mut self,
        address: &Validated<ContentHash>,
        request: ambre_convert::Conversion,
    ) {
        if !self.pictures.is_loading(address) {
            self.pictures.forget(address);
            self.pictures.want(address);
        }
        let id = ambre_bus::next_request();
        self.decoding.insert(id, address.clone());
        self.decode_outbox.push((id, request));
    }

    /// The decodes this document owes the converter thread, drained. The
    /// Logic dispatcher sends each one and never waits for it.
    pub fn take_decode_requests(&mut self) -> Vec<(Seq<Request>, ambre_convert::Conversion)> {
        std::mem::take(&mut self.decode_outbox)
    }

    /// The answer of a decode this document asked for, or `None` when the
    /// ticket is not one of its own. A module that did not load fails the
    /// picture as unavailable, and a reader may ask again. A file the module
    /// refused, or an answer of another kind, fails it as undecodable
    /// (`PROSE-FEAT-331`).
    pub fn handle_decoded(
        &mut self,
        id: Seq<Request>,
        decoded: Result<ambre_convert::Converted, MediaFailure>,
    ) -> Option<ProseOutcome> {
        let address = self.decoding.remove(&id)?;
        let decoded = decoded.and_then(|converted| {
            picture::from_converted(converted).ok_or(MediaFailure::Undecodable)
        });
        Some(match decoded {
            Ok(decoded) => self.hold_picture(&address, Arc::new(decoded)),
            Err(failure) => self.picture_failed(&address, failure),
        })
    }

    /// Hold `decoded` under `address`, then tell the view of it and of every
    /// address the cap evicted.
    fn hold_picture(
        &mut self,
        address: &Validated<ContentHash>,
        decoded: Arc<DecodedPicture>,
    ) -> ProseOutcome {
        let evicted = self.pictures.insert(address, decoded);
        let mut display = vec![self.picture_state(address)];
        display.extend(evicted.iter().map(|gone| self.picture_state(gone)));
        ProseOutcome::display_only(display)
    }

    fn picture_failed(
        &mut self,
        address: &Validated<ContentHash>,
        failure: MediaFailure,
    ) -> ProseOutcome {
        self.pictures.fail(address, failure);
        ProseOutcome::display_only(vec![self.picture_state(address)])
    }

    /// Write the block of a picture chosen from a file, now that its address
    /// came back, and show it from the decode already made.
    fn insert_uploaded(
        &mut self,
        pending: PendingInsert,
        address: &Validated<ContentHash>,
    ) -> ProseOutcome {
        let PendingInsert {
            parent_id,
            after_id,
            alt,
            size,
            shown,
        } = pending;
        let mut outcome = self.insert_image(parent_id, after_id, address, &alt, size);
        if outcome.update.is_some() {
            self.ask_decode(address, shown);
            outcome.display.push(self.picture_state(address));
        }
        outcome
    }

    /// The answer of an upload that stored nothing: the author is told, and
    /// nothing is written (`PROSE-FEAT-318`).
    fn upload_refused() -> ProseOutcome {
        ProseOutcome::display_only(vec![ProseEvent::Error(ProseError::new(
            RefusedAction::Command(ProseCommand::INSERT_IMAGE_NAME),
            ProseRefusal::PictureNotStored,
        ))])
    }

    /// The live picture blocks addressing one address. Sorted, so two peers
    /// name them in one order.
    pub(super) fn blocks_showing(&self, address: &Validated<ContentHash>) -> Vec<BlockId> {
        let tree = document::blocks(&self.doc);
        let mut ids: Vec<TreeID> = tree
            .nodes()
            .into_iter()
            .filter(|id| {
                picture::read_image(&tree, id)
                    .and_then(|record| record.address)
                    .as_ref()
                    == Some(address)
            })
            .collect();
        ids.sort_unstable();
        ids.into_iter().map(block_id).collect()
    }

    /// What the view shows for `address` now. Read by a test.
    #[cfg(test)]
    pub(crate) fn shown(&self, address: &Validated<ContentHash>) -> crate::message::PictureShown {
        self.pictures.shown(address)
    }
}

/// A display side as the document stores it: a whole number of pixels.
fn side(px: ambre_core::Px<ambre_core::Doc>) -> LoroValue {
    // A side clamped under the display bound fits an `i64` exactly.
    #[expect(clippy::cast_possible_truncation, reason = "a clamped display side")]
    LoroValue::I64(px.round().get() as i64)
}

/// The unit tests of the `pictures` module.
#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;
