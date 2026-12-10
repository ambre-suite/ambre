//! Atomic foreign-file import into [`ToileState`](super::ToileState)
//! (`toile-import-export`). An [`ImportBatch`](crate::logic::interop::ImportBatch)
//! produced by a pure converter is applied here as ONE undo group. The pass
//! order resolves every slot / group reference before it is used. It is
//! creates -> styles -> groups -> connectors -> media -> `rebuild_caches`.
//!
//! A large batch is applied in slices of [`IMPORT_SLICE`] units, one commit
//! each, so the Logic thread answers other messages between them
//! (`TOILE-IO-028`). One Loro undo group spans every slice.

use ambre_core::Count;
use ambre_core::Validated;
use ambre_core::hash::HashMap;
use ambre_core::index::Pos;

use crate::message::ToileConstruct;
use ambre_bus::RestEvent;
use ambre_bus::interop::{
    ConversionProgress, Direction, InteropAnswer, InteropError, Occurrences, Outcome, Steps,
};
use ambre_core::Seq;
use kurbo::Point;
use loro::{LoroMap, LoroValue};

use crate::logic::command::{
    ImportSlot, InitContent, MediaRef, Request, ToileCommand, ToileEvent, ToileOutcome,
    ToileRequest,
};
use crate::logic::interop::{
    ContentHash, ImportBatch, ImportConnector, ImportElement, ImportError, ImportFrame,
    ImportFrameRank, ImportGroup, ImportGroupRank, ImportRef, ImportReport, Limits, MediaBlob,
    import_board, import_raster, import_svg, place_batch_at,
};
use crate::message::ElementStyle;
use ambre_core::id::{Element, Id};

use super::ToileState;
use ambre_core::crdt::CrdtName as _;

/// A JPEG picture whose thumbnail the converter thread decodes. The file and
/// its drop point wait here, and nothing is applied until the answer lands
/// (`TOILE-IO-131`).
pub(super) struct PendingPicture {
    data: ambre_core::Payload<ambre_client_core::FileBytes>,
    size: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
    at: Point,
}

/// What a converter module read for the import in flight.
pub(super) enum ConvertedFile {
    /// The drawing of an SVG file, or why the module gave none.
    Drawing(Result<ambre_convert::images::SvgTree, InteropError>),
    /// The pixels of a WebP picture, or why the module gave none.
    Picture(Result<ambre_convert::images::Pixels, InteropError>),
    /// The board of a Figma or a Miro export, or why the module gave none.
    Board(Result<ambre_convert::boards::BoardTree, InteropError>),
    /// The deck the Office module read from a presentation, with the
    /// thumbnail of each JPEG picture, or why the module gave none.
    Deck(Result<ReadDeck, InteropError>),
}

/// The deck the Office module read, and the thumbnails it decoded: one per
/// picture of the deck, in slide order then item order.
pub(super) struct ReadDeck {
    pub(super) deck: ambre_pptx::model::ImportedDeck,
    pub(super) thumbs: Vec<Option<ambre_convert::images::Pixels>>,
}
use super::names::{Fields, MediaKey, Root};

/// Rewrite the pending `slot` to the real blake2b `hash` in both the `media`
/// blob at `slot` and every `image` element that referenced it
/// (`toile-media`). Called as each upload confirmation lands, so by the time
/// the batch is applied no pending slot survives.
fn rewrite_hash(batch: &mut ImportBatch, slot: Pos<ImportSlot>, hash: &Validated<ContentHash>) {
    let pending = MediaRef::Pending(slot);
    let stored = MediaRef::Stored(hash.clone());
    if let Some(blob) = slot.to_index().and_then(|i| batch.media.get_mut(i)) {
        blob.media = stored.clone();
    }
    for cmd in &mut batch.commands {
        if let ToileCommand::CreateElement {
            content: InitContent::Image(media),
            ..
        } = cmd
            && *media == pending
        {
            *media = stored.clone();
        }
    }
}

/// An import applied only once every embedded media blob has a real content hash
/// back from Sync (`toile-media`). Holds the fully converted batch and the set
/// of upload `Seq<Request>`s still outstanding. Each id maps to the `media` slot
/// it will resolve.
pub(super) struct PendingImport {
    batch: ImportBatch,
    /// Outstanding `UploadMedia` request -> the `batch.media` index it fills.
    outstanding: HashMap<Seq<Request>, Pos<ImportSlot>>,
}

/// A number of import units. A unit is one create, one style, one group,
/// one connector or one frame.
pub enum ImportUnits {}

impl ambre_core::NarrowCount for ImportUnits {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ImportUnitCount");
}

/// A sliced import reports its progress in its own units (`INTEROP-008`).
impl ambre_core::Recounts<ImportUnits> for Steps {}

/// How many entries the board's `media` map holds, or a seed added.
pub enum MediaEntries {}

impl ambre_core::NarrowCount for MediaEntries {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("MediaEntryCount");
}

/// How many imports wait on their media uploads.
pub enum PendingImports {}

impl ambre_core::NarrowCount for PendingImports {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PendingImportCount");
}

/// How many units one slice of an import applies (`TOILE-IO-028`). A slice
/// size is a bound, not a count: nothing counts it up. A running import only
/// adds it to the units it has applied.
#[derive(Debug, Clone, Copy)]
pub(super) struct ImportSlice(Count<ImportUnits>);

impl ImportSlice {
    /// The units applied once one more slice runs after `done` of them.
    fn end_after(self, done: Count<ImportUnits>) -> Count<ImportUnits> {
        done.plus(self.get())
    }

    /// The units one slice applies.
    pub(super) const fn get(self) -> Count<ImportUnits> {
        self.0
    }
}

/// The slice a running import applies per call. The `import` bench reads its
/// cost against the keystroke pass row of `ambre-spec-budgets.md`.
pub(super) const IMPORT_SLICE: ImportSlice = ImportSlice(Count::<ImportUnits>::new(64));

/// How much of a running import one call applies.
#[derive(Clone, Copy)]
enum ImportPace {
    /// One slice of [`IMPORT_SLICE`] units, so the board's other commands
    /// wait no longer than that.
    Slice,
    /// Every unit left, before an edit or a second import.
    Whole,
}

/// An import being applied one slice at a time (`TOILE-IO-028`). The Logic
/// thread resumes it between its messages, so a large file never holds the
/// board's other commands back for longer than one slice.
pub(super) struct ImportJob {
    /// The creates not applied yet, in slot order.
    commands: std::vec::IntoIter<ToileCommand>,
    /// How many creates the batch carried.
    creates: Count<ImportUnits>,
    styles: Vec<Option<ElementStyle>>,
    rotations: Vec<ambre_core::Radians>,
    groups: Vec<ImportGroup>,
    frames: Vec<ImportFrame>,
    connectors: Vec<ImportConnector>,
    turns: Vec<ambre_core::Radians>,
    media: Vec<MediaBlob>,
    report: ImportReport,
    /// The element each create slot minted, `None` when it was rejected.
    slot_ids: Vec<Option<Id<Element>>>,
    /// The group each group entry built, `None` when it was not.
    group_ids: Vec<Option<Id<Element>>>,
    /// Units applied so far, across the four phases in order.
    done: Count<ImportUnits>,
}

impl ImportJob {
    fn new(batch: ImportBatch) -> Self {
        let creates = batch.commands.len();
        Self {
            commands: batch.commands.into_iter(),
            creates: Count::<ImportUnits>::of(creates),
            styles: batch.styles,
            rotations: batch.rotations,
            group_ids: Vec::with_capacity(batch.groups.len()),
            groups: batch.groups,
            frames: batch.frames,
            connectors: batch.connectors,
            turns: batch.turns,
            media: batch.media,
            report: batch.report,
            slot_ids: Vec::with_capacity(creates),
            done: Count::<ImportUnits>::ZERO,
        }
    }

    fn total(&self) -> Count<ImportUnits> {
        self.creates
            .plus(Count::<ImportUnits>::of(self.styles.len()))
            .plus(Count::<ImportUnits>::of(self.groups.len()))
            .plus(Count::<ImportUnits>::of(self.frames.len()))
            .plus(Count::<ImportUnits>::of(self.connectors.len()))
    }

    /// Where the next unit falls: its phase, and its rank in that phase. A
    /// rank is what the earlier phases leave of `done`, so the subtraction
    /// runs here alone, on the lengths of the phase vectors.
    fn step(&self) -> ImportStep {
        let done = usize::try_from(self.done.get()).unwrap_or(usize::MAX);
        let creates = usize::try_from(self.creates.get()).unwrap_or(usize::MAX);
        let Some(rank) = done.checked_sub(creates) else {
            return ImportStep::Create(Pos::<ImportElement>::from_usize(done));
        };
        if rank < self.styles.len() {
            return ImportStep::Style(Pos::<ImportElement>::from_usize(rank));
        }
        let rank = rank - self.styles.len();
        if rank < self.groups.len() {
            return ImportStep::Group(Pos::<ImportGroupRank>::from_usize(rank));
        }
        let rank = rank - self.groups.len();
        if rank < self.frames.len() {
            return ImportStep::Frame(Pos::<ImportFrameRank>::from_usize(rank));
        }
        self.connectors
            .get(rank - self.frames.len())
            .cloned()
            .map_or(ImportStep::Past, ImportStep::Connector)
    }
}

/// The phase of one import unit, with what that phase needs to apply it.
enum ImportStep {
    /// The create at this slot.
    Create(Pos<ImportElement>),
    /// The style of the element at this slot.
    Style(Pos<ImportElement>),
    /// The group at this rank.
    Group(Pos<ImportGroupRank>),
    /// The frame at this rank of the batch's frames.
    Frame(Pos<ImportFrameRank>),
    /// This connector.
    Connector(ImportConnector),
    /// No unit: the job is past its last frame.
    Past,
}

impl ToileState {
    /// Map the drawing the images module read from a dropped SVG document,
    /// and apply it (`toile-import-export`). `Err` carries the module's
    /// refusal, or why it did not load.
    pub(super) fn import_svg_drawing(
        &mut self,
        read: Result<ambre_convert::images::SvgTree, InteropError>,
        at: Point,
    ) -> ToileOutcome {
        match read {
            Ok(tree) => self.begin_import(import_svg(&tree, &Limits::default()), at),
            Err(error) => Self::interop_failed(Direction::Import, error),
        }
    }

    /// Map the board the images module read from a Figma or a Miro export,
    /// and apply it (`toile-import-export`). `Err` carries the module's
    /// refusal, or why it did not load.
    pub(super) fn import_board_file(
        &mut self,
        read: Result<ambre_convert::boards::BoardTree, InteropError>,
        at: Point,
    ) -> ToileOutcome {
        match read {
            Ok(tree) => self.begin_import(import_board(&tree, &Limits::default()), at),
            Err(error) => Self::interop_failed(Direction::Import, error),
        }
    }

    /// Map the deck the Office module read from a presentation onto frames
    /// of the deck, and apply it (`toile-pptx-import`). `format` names the
    /// file in the report. `Err` carries the module's refusal, or why it did
    /// not load.
    pub(super) fn import_deck_file(
        &mut self,
        read: Result<ReadDeck, InteropError>,
        format: ambre_bus::interop::FileFormat,
        at: Point,
    ) -> ToileOutcome {
        match read {
            Ok(read) => self.begin_import(
                crate::logic::interop::import_deck(
                    &read.deck,
                    &read.thumbs,
                    format,
                    &Limits::default(),
                ),
                at,
            ),
            Err(error) => Self::interop_failed(Direction::Import, error),
        }
    }

    /// Convert a dropped raster image and apply it (`toile-import-export`). The mime
    /// is re-derived from the bytes by the decoder; the parameter is accepted for
    /// the command surface but not needed here.
    ///
    /// A JPEG is decoded on the converter thread. Its header is held to the
    /// bound here. The board then waits for the thumbnail, with nothing
    /// applied (`TOILE-IO-131`).
    pub(super) fn import_image_bytes(
        &mut self,
        bytes: &ambre_core::Payload<ambre_client_core::FileBytes>,
        at: Point,
    ) -> ToileOutcome {
        if !ambre_convert::jpeg::is_jpeg(bytes) {
            return self.begin_import(import_raster(bytes, &Limits::default()), at);
        }
        let limits = Limits::default();
        let Some(size) = ambre_convert::jpeg::stored_size(bytes) else {
            return Self::interop_failed(
                Direction::Import,
                InteropError::ParseFailed(ambre_core::FileRefusal::Malformed),
            );
        };
        if let Err(e) = limits.check_image_dims(size) {
            return Self::interop_failed(Direction::Import, e.interop());
        }
        let id = ambre_bus::next_request();
        self.decoding.insert(
            id,
            PendingPicture {
                data: bytes.clone(),
                size,
                at,
            },
        );
        ToileOutcome {
            display: Vec::new(),
            update: None,
            ephemeral: None,
            requests: vec![ToileRequest::DecodePicture {
                id,
                request: ambre_convert::jpeg::JpegDecode {
                    data: bytes.clone(),
                    bound: limits.max_image,
                    size: ambre_convert::images::thumb_size(size),
                    turn: ambre_convert::jpeg::JpegTurn::Stored,
                },
            }],
        }
    }

    /// The answer of the converter thread for a JPEG this board inserts: the
    /// picture lands where the user dropped it. A module may not load, offline
    /// on a first use, or it may refuse the file. The import then fails with
    /// the reason, and the board is not touched (`TOILE-IO-132`). A ticket
    /// this board does not hold answers nothing.
    pub fn handle_decoded(
        &mut self,
        id: Seq<Request>,
        thumb: Result<ambre_convert::images::Pixels, ambre_convert::JobFailure>,
    ) -> ToileOutcome {
        let Some(PendingPicture { data, size, at }) = self.decoding.remove(&id) else {
            return ToileOutcome::display_only(Vec::new());
        };
        let thumb = match thumb {
            Ok(thumb) => thumb,
            Err(failure) => {
                let error = match failure {
                    ambre_convert::JobFailure::Unavailable => {
                        InteropError::Stopped(ambre_core::StopCause::ConverterUnavailable)
                    }
                    ambre_convert::JobFailure::Refused => {
                        InteropError::ParseFailed(ambre_core::FileRefusal::Malformed)
                    }
                };
                return Self::interop_failed(Direction::Import, error);
            }
        };
        let media = MediaRef::Pending(Pos::<ImportSlot>::ZERO);
        let batch = crate::logic::interop::jpeg_blob(data, size, &thumb, &Limits::default(), media)
            .map(crate::logic::interop::raster_batch);
        self.begin_import(batch, at)
    }

    /// Route a converted batch. A parse / limit failure aborts with a failure
    /// and nothing is applied. A media-free batch takes the FAST PATH and lands
    /// now in one undo group. A media-bearing batch is stashed as a
    /// [`PendingImport`] and issues one `UploadMedia` request per blob, applying
    /// nothing until every real hash returns (`toile-media`).
    fn begin_import(
        &mut self,
        converted: Result<ImportBatch, ImportError>,
        at: Point,
    ) -> ToileOutcome {
        let mut batch = match converted {
            Ok(b) => b,
            Err(e) => return Self::interop_failed(Direction::Import, e.interop()),
        };
        // The file lands where the user put it, before anything is applied
        // (`TOILE-IO-023`). The media round trip may hold the batch for a while,
        // and the drop point is a fact of the gesture, not of the answer.
        place_batch_at(&mut batch, at);
        if batch.media.is_empty() {
            return self.finish_import(batch);
        }
        // Async media: one upload per blob, nothing applied yet.
        let mut outstanding = HashMap::default();
        let mut requests = Vec::with_capacity(batch.media.len());
        for (slot, blob) in batch.media.iter().enumerate() {
            let id = ambre_bus::next_request();
            outstanding.insert(id, Pos::<ImportSlot>::from_usize(slot));
            requests.push(ToileRequest::UploadMedia {
                id,
                data: blob.plaintext.clone(),
            });
        }
        self.pending_imports
            .push(PendingImport { batch, outstanding });
        ToileOutcome {
            display: Vec::new(),
            update: None,
            ephemeral: None,
            requests,
        }
    }

    /// Start applying a fully-resolved batch, and apply its first slice now
    /// (`TOILE-IO-028`). A batch of one slice or less lands whole in this
    /// call; a larger one leaves a job the Logic thread resumes between its
    /// messages.
    ///
    /// An import already running is finished first, so two imports never share
    /// an undo group. One Loro undo group spans every slice, which keeps the
    /// whole file one undo step (`TOILE-IO-001`).
    fn finish_import(&mut self, batch: ImportBatch) -> ToileOutcome {
        self.start_import(batch, ImportPace::Slice)
    }

    /// Open the import's undo group and apply its first `pace`.
    fn start_import(&mut self, batch: ImportBatch, pace: ImportPace) -> ToileOutcome {
        let mut display = self.finish_running_import();
        self.doc.commit();
        self.history.seal();
        self.import_job = Some(Box::new(ImportJob::new(batch)));
        display.extend(self.run_import(pace));
        self.emit_with_update(display)
    }

    /// Apply a batch whole, in one call, and hand back its report: the tests'
    /// way past the media round trip and the slicing.
    #[cfg(test)]
    pub(crate) fn apply_import(&mut self, batch: ImportBatch) -> (ImportReport, ToileOutcome) {
        let outcome = self.start_import(batch, ImportPace::Whole);
        let report = outcome
            .display
            .iter()
            .find_map(|e| match e {
                ToileEvent::Interop(InteropAnswer::ImportCompleted { report }) => {
                    Some(report.clone())
                }
                _ => None,
            })
            .expect("a whole import closes with its report");
        (report, outcome)
    }

    /// Whether an import is still being applied (`TOILE-IO-028`). The Logic
    /// thread reads it to come back to this board without waiting for a
    /// message.
    #[must_use]
    pub fn has_pending_work(&self) -> bool {
        self.import_job.is_some()
    }

    /// Apply the next slice of the running import: at most [`IMPORT_SLICE`]
    /// units, one commit and one delta (`TOILE-IO-028`). The last slice closes
    /// the import and carries its report. With no import running it answers
    /// nothing.
    pub fn resume(&mut self) -> ToileOutcome {
        if self.import_job.is_none() {
            return ToileOutcome::display_only(Vec::new());
        }
        let display = self.run_import(ImportPace::Slice);
        let outcome = self.emit_with_update(display);
        self.announce_write(outcome)
    }

    /// Apply the rest of a running import at once, without flushing its delta.
    ///
    /// Called before a command that writes the board, and before a second
    /// import. The command's own flush then carries both, in one delta. An
    /// edit therefore never lands inside the import's undo group, and never
    /// between two of its slices.
    pub(super) fn finish_running_import(&mut self) -> Vec<ToileEvent> {
        if self.import_job.is_none() {
            return Vec::new();
        }
        self.run_import(ImportPace::Whole)
    }

    /// Apply the `pace` of the running import, then commit. The caller
    /// flushes the delta. A slice short of the end repaints, and the last one
    /// closes the import.
    fn run_import(&mut self, pace: ImportPace) -> Vec<ToileEvent> {
        let Some(mut job) = self.import_job.take() else {
            return Vec::new();
        };
        let end = match pace {
            ImportPace::Slice => IMPORT_SLICE.end_after(job.done).min(job.total()),
            ImportPace::Whole => job.total(),
        };
        while job.done < end {
            self.apply_unit(&mut job);
            job.done = job.done.incremented();
        }
        self.doc.commit();
        if job.done < job.total() {
            // Each slice short of the end says how far the import got
            // (`INTEROP-008`), counted in the batch's own units.
            let progress = ConversionProgress::new(
                Direction::Import,
                Count::<Steps>::recount(job.done),
                Count::<Steps>::recount(job.total()),
            );
            self.import_job = Some(job);
            return vec![
                self.viewport_event(),
                ToileEvent::Interop(InteropAnswer::Progress(progress)),
            ];
        }
        self.close_import(*job)
    }

    /// The import's last step: the media map, the commit that ends the undo
    /// group, and one rebuild of every derived cache.
    fn close_import(&mut self, job: ImportJob) -> Vec<ToileEvent> {
        let ImportJob {
            media,
            mut report,
            slot_ids,
            frames,
            ..
        } = job;
        self.seed_media(&media);
        self.doc.commit();
        self.history.close();
        self.rebuild_caches();
        report.record_count(
            ToileConstruct::Element,
            Outcome::Carried,
            Count::<Occurrences>::of(slot_ids.iter().filter(|s| s.is_some()).count()),
        );
        let mut events = vec![
            self.viewport_event(),
            ToileEvent::Interop(InteropAnswer::ImportCompleted { report }),
        ];
        // The deck panel holds no order of its own, so a deck the import grew
        // is read again (`TOILE-UI-343`).
        if !frames.is_empty() {
            events.push(ToileEvent::DeckChanged);
        }
        events
    }

    /// Handle a service-plane response routed back to this document
    /// (`toile-media`): a `MediaUploaded` fills one outstanding upload of a
    /// pending import with its real hash. When the last blob resolves, the batch
    /// lands atomically. An id matching no pending import is a stale response
    /// (the import was undone / the doc reopened) and is dropped.
    ///
    /// # Panics
    ///
    /// When the outstanding upload it just matched is absent from the pending
    /// import. The position lookup above establishes it.
    pub fn handle_service_event(&mut self, id: Seq<Request>, evt: RestEvent) -> ToileOutcome {
        let RestEvent::MediaUploaded { content_hash, .. } = evt else {
            // Only upload confirmations concern an import; ignore anything else.
            return ToileOutcome::display_only(Vec::new());
        };
        let Some(pos) = self
            .pending_imports
            .iter()
            .position(|p| p.outstanding.contains_key(&id))
        else {
            return ToileOutcome::display_only(Vec::new());
        };
        let Some(pending) = self.pending_imports.get_mut(pos) else {
            return ToileOutcome::display_only(Vec::new());
        };
        if let Some(slot) = pending.outstanding.remove(&id) {
            rewrite_hash(&mut pending.batch, slot, &content_hash);
        }
        let ready = pending.outstanding.is_empty();
        if !ready {
            // More uploads still in flight; apply nothing yet.
            return ToileOutcome::display_only(Vec::new());
        }
        let pending = self.pending_imports.remove(pos);
        self.finish_import(pending.batch)
    }

    /// Handle a service-plane failure routed back to this document
    /// (`toile-media`): a failed media upload aborts the whole pending import
    /// (atomicity), leaving the board untouched. An id matching no pending
    /// import is dropped.
    pub fn handle_service_error(
        &mut self,
        id: Seq<Request>,
        failure: ambre_core::ApiFailure,
    ) -> ToileOutcome {
        let Some(pos) = self
            .pending_imports
            .iter()
            .position(|p| p.outstanding.contains_key(&id))
        else {
            return ToileOutcome::display_only(Vec::new());
        };
        self.pending_imports.remove(pos);
        Self::interop_failed(
            Direction::Import,
            InteropError::Stopped(ambre_core::StopCause::UploadFailed(failure)),
        )
    }

    /// Number of imports awaiting media uploads. Test / integration accessor.
    pub fn pending_import_count(&self) -> Count<PendingImports> {
        Count::<PendingImports>::of(self.pending_imports.len())
    }

    /// Apply one unit of the running import. The units run in a strict order,
    /// so every slot or group reference resolves before it is used:
    ///
    /// 1. **creates** -> `create_element_inner`, minting an [`Id<Element>`] per slot;
    /// 2. **styles** -> `restyle_inner` on the slot's fresh element (style is an
    ///    independent LWW register, so it cannot ride the create);
    /// 3. **groups** -> `group_inner`, innermost-first, so a `Group(i)` member
    ///    always resolves to an already-built group;
    /// 4. **connectors** -> `create_connector_inner`, endpoints resolved by ref.
    ///
    /// The media map and the cache rebuild follow in
    /// [`close_import`](Self::close_import). A create that unexpectedly fails is
    /// recorded in the report and its slot left unresolved, so any group or
    /// connector referencing it is skipped. A trusted converter should never
    /// emit one.
    fn apply_unit(&mut self, job: &mut ImportJob) {
        match job.step() {
            ImportStep::Create(slot) => self.apply_import_create(job, slot),
            ImportStep::Style(slot) => {
                let unit = slot.to_usize();
                if let (Some(Some(id)), Some(Some(style))) =
                    (job.slot_ids.get(unit), job.styles.get(unit))
                {
                    self.restyle_inner(std::slice::from_ref(id), style);
                }
            }
            ImportStep::Group(rank) => self.apply_import_group(job, rank),
            ImportStep::Frame(rank) => self.apply_import_frame(job, rank),
            ImportStep::Connector(conn) => self.apply_import_connector(job, &conn),
            // `done` stops at the last frame, so a unit past them is no unit.
            ImportStep::Past => {}
        }
    }

    /// Apply the create at `slot`, the next one the job's iterator holds.
    fn apply_import_create(&mut self, job: &mut ImportJob, slot: Pos<ImportElement>) {
        let unit = slot.to_usize();
        let created = match job.commands.next() {
            Some(ToileCommand::CreateElement {
                kind,
                at,
                size,
                content,
                fill,
                ..
            }) => self
                .create_element_inner(kind, at, size, content, fill)
                .ok(),
            // The batch contract is creates-only; anything else is a
            // converter bug. Drop it rather than corrupt slot indices.
            _ => None,
        };
        // A rotation cannot ride the create, as a style cannot. It joins the
        // same unit, so the box the next group reads is already turned.
        if let (Some(id), Some(radians)) = (&created, job.rotations.get(unit))
            && *radians != ambre_core::Radians::ZERO
            && let Some(em) = self.element_map(id)
        {
            let _ = em.insert(super::names::ElementKey::Rot, radians.get());
            self.update_bounds(id, &em);
        }
        if created.is_none() {
            tracing::warn!("[Toile] the import could not create its element at slot {unit}");
            job.report.record(ToileConstruct::Element, Outcome::Dropped);
        }
        if let (Some(id), Some(turn)) = (&created, job.turns.get(unit))
            && *turn != ambre_core::Radians::ZERO
        {
            self.turn_inner(id, *turn);
        }
        job.slot_ids.push(created);
    }

    /// Build the group at `rank`, innermost first, so a `Group(i)` member
    /// always resolves to a group already built.
    fn apply_import_group(&mut self, job: &mut ImportJob, rank: Pos<ImportGroupRank>) {
        let unit = rank.to_usize();
        if let Some(group) = job.groups.get(unit) {
            let members: Vec<Id<Element>> = group
                .members
                .iter()
                .filter_map(|r| self.resolve_ref(*r, &job.slot_ids, &job.group_ids))
                .collect();
            // Fewer than two resolved members: the element skips already
            // say why, so the group drops without a second line.
            let built = if members.len() < 2 {
                None
            } else {
                match self.group_inner(&members) {
                    Ok(id) => Some(id),
                    Err(e) => {
                        tracing::warn!("[Toile] the import could not build group {unit}: {e:?}");
                        job.report.record(ToileConstruct::Group, Outcome::Dropped);
                        None
                    }
                }
            };
            if built.is_some() {
                // Seed the fresh group's derived bounds now, so a later
                // `Group(i)` member passes `group_inner`'s existence check
                // (bounds-keyed) before the final `rebuild_caches`.
                self.recompute_groups();
            }
            job.group_ids.push(built);
        }
    }

    /// Title the frame at `rank` and fill it with its members, resolved
    /// through the slots and groups built (`TOILE-IO-140`). A frame whose
    /// create was refused has no members to take, and the create's own skip
    /// already says why. A frame of a deck joins the end of the deck with its
    /// notes (`toile-pptx-import`).
    fn apply_import_frame(&mut self, job: &mut ImportJob, rank: Pos<ImportFrameRank>) {
        let Some(entry) = job.frames.get(rank.to_usize()) else {
            return;
        };
        let Some(frame) =
            self.resolve_ref(ImportRef::Slot(entry.frame), &job.slot_ids, &job.group_ids)
        else {
            return;
        };
        let members: Vec<Id<Element>> = entry
            .members
            .iter()
            .filter_map(|r| self.resolve_ref(*r, &job.slot_ids, &job.group_ids))
            .collect();
        if let Some(notes) = &entry.notes {
            self.fill_frame_inner(&frame, &members, &entry.name);
            if let Some(slide) = self.frame(&frame) {
                self.append_slides_inner(&[(slide, notes.as_str())]);
            }
            return;
        }
        if let Some(fm) = self.element_map(&frame) {
            let name: String = entry
                .name
                .trim()
                .chars()
                .take(crate::message::FRAME_NAME_MAX.to_usize())
                .collect();
            if !name.is_empty() {
                let _ = fm.insert(super::names::ElementKey::Name, name.as_str());
            }
        }
        if !members.is_empty() {
            self.frame_children_inner(&frame, &members, &[]);
            // A member taken into the frame leaves no box behind in a group.
            self.recompute_groups();
        }
    }

    /// Draw `conn`, its two ends resolved through the slots and groups built.
    fn apply_import_connector(&mut self, job: &mut ImportJob, conn: &ImportConnector) {
        let (Some(from), Some(to)) = (
            self.resolve_ref(conn.from, &job.slot_ids, &job.group_ids),
            self.resolve_ref(conn.to, &job.slot_ids, &job.group_ids),
        ) else {
            job.report
                .record(ToileConstruct::Connector, Outcome::Dropped);
            return;
        };
        // A refused connector is left out and reported, as a refused create.
        if let Err(e) = self.create_connector_inner(
            from,
            conn.from_anch,
            to,
            conn.to_anch,
            conn.path_type,
            conn.arrows,
        ) {
            tracing::warn!("[Toile] the import could not draw a connector: {e:?}");
            job.report
                .record(ToileConstruct::Connector, Outcome::Dropped);
        }
    }

    /// Resolve an [`ImportRef`] to a live [`Id<Element>`], or `None` if its slot or
    /// group was not created, or a peer deleted it between two slices.
    fn resolve_ref(
        &self,
        r: ImportRef,
        slot_ids: &[Option<Id<Element>>],
        group_ids: &[Option<Id<Element>>],
    ) -> Option<Id<Element>> {
        let id = match r {
            ImportRef::Slot(i) => slot_ids.get(i.to_usize()).cloned().flatten(),
            ImportRef::Group(i) => group_ids.get(i.to_usize()).cloned().flatten(),
        }?;
        self.bounds.contains_key(&id).then_some(id)
    }
    /// Populate the `media` root map from a batch's plaintext blobs
    /// (`toile-elements`), **without** committing. Each blob's `hash` (the real
    /// blake2b, resolved Sync-side by the time this runs) keys a `{w, h, mime,
    /// thumb}` map. Dedup is content-addressed: a hash already present is
    /// left untouched, so N elements sharing one image seed exactly one entry.
    /// Returns the count of NEW entries created (existing keys are skipped).
    ///
    /// Commit-free by design: the caller (`apply_import`) folds this into the one
    /// import undo group alongside the element creates.
    pub(super) fn seed_media(&mut self, blobs: &[MediaBlob]) -> Count<MediaEntries> {
        let media = self.doc.get_map(Root::Media.as_str());
        let mut created = Count::<MediaEntries>::ZERO;
        for blob in blobs {
            let Some(key) = blob.media.stored().map(Validated::as_str) else {
                // No address from Sync yet: a pending slot never becomes a key.
                continue;
            };
            if media.get(key).is_some() {
                // The entry already exists (dedup).
                continue;
            }
            let Ok(entry) = media
                .insert_container(key, LoroMap::new())
                .map(Fields::<MediaKey>::new)
            else {
                continue;
            };
            let _ = entry.insert(MediaKey::W, i64::from(blob.size.width.get()));
            let _ = entry.insert(MediaKey::H, i64::from(blob.size.height.get()));
            let _ = entry.insert(MediaKey::Mime, blob.mime.as_str());
            let _ = entry.insert(
                MediaKey::Thumb,
                LoroValue::Binary(blob.thumb.as_bytes().to_vec().into()),
            );
            created = created.incremented();
        }
        created
    }

    /// Number of entries in the `media` map. Test / integration accessor.
    pub fn media_count(&self) -> Count<MediaEntries> {
        match self.doc.get_map(Root::Media.as_str()).get_deep_value() {
            LoroValue::Map(m) => Count::<MediaEntries>::of(m.len()),
            _ => Count::<MediaEntries>::ZERO,
        }
    }

    /// The `(w, h, mime)` load-info of a media entry, if present. Test accessor.
    #[cfg(test)]
    pub(super) fn media_meta(&self, hash: &str) -> Option<(i64, i64, String)> {
        let LoroValue::Map(m) = self.doc.get_map(Root::Media.as_str()).get_deep_value() else {
            return None;
        };
        let LoroValue::Map(entry) = m.get(hash)? else {
            return None;
        };
        let entry = super::names::FieldValues::<MediaKey>::new(entry);
        let w = match entry.get(MediaKey::W)? {
            LoroValue::I64(v) => *v,
            _ => return None,
        };
        let h = match entry.get(MediaKey::H)? {
            LoroValue::I64(v) => *v,
            _ => return None,
        };
        let mime = match entry.get(MediaKey::Mime)? {
            LoroValue::String(s) => s.to_string(),
            _ => return None,
        };
        Some((w, h, mime))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;

/// A PowerPoint file onto the board (`toile-pptx-import`), through the
/// Office engine the host links in place, the media round trip answered as
/// Sync answers it.
#[cfg(test)]
#[path = "import_pptx_tests.rs"]
mod pptx_tests;
