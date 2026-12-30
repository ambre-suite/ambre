//! The exports of the data plane: a Toile deck to PDF or PNG, an `.ambre` file
//! plain or sealed, and the files they answer with.

use super::*;

impl LogicState {
    /// Start the export of a Toile deck to a PDF (`toile-pdf-export`,
    /// `TOILE-IO-029`). The board is read once, here, and the pages are then
    /// recorded one per pass (the `deck_export` module).
    ///
    /// Every refusal reaches the user as a shared failure. A build without the
    /// export compiled in and a session whose fonts have not landed answer by
    /// name. So do a board with nothing to draw and a serializer that gave up.
    pub(crate) fn export_toile_pdf(&mut self, document_id: Id<Document>) {
        self.settle_import(document_id);
        let Some(DocState::Toile(state)) = self.docs.get(&document_id).map(|d| &d.state) else {
            tracing::warn!("Logic: PDF export asked of a document that is not a board");
            return;
        };
        match record_deck_of(state, self.export_cx.as_ref()) {
            Ok(recording) => self.start_deck_export(document_id, recording),
            Err(cause) => {
                let answer = deck_file_answer(
                    Err(cause),
                    ToileReport::new(Direction::Export, FileFormat::Pdf),
                );
                self.dispatch_outcome(
                    document_id,
                    vec![AppEvent::Toile(answer)],
                    None,
                    None,
                    Vec::new(),
                );
            }
        }
    }

    /// Write the board as an SVG document or as a showcase page. The charts
    /// of both take the base faces, which live here.
    pub(crate) fn export_toile_drawing(
        &mut self,
        document_id: Id<Document>,
        export: &ambre_toile::message::ToileExport,
    ) {
        self.settle_import(document_id);
        let Self {
            docs, export_cx, ..
        } = self;
        let Some(DocState::Toile(state)) = docs.get(&document_id).map(|d| &d.state) else {
            tracing::warn!("Logic: drawing asked of a document that is not a board");
            return;
        };
        let fonts = export_cx.as_mut();
        let outcome = match export {
            ambre_toile::message::ToileExport::Showcase => state.export_showcase_document(fonts),
            _ => state.export_svg_document(fonts),
        };
        let answer = outcome.display.into_iter().map(AppEvent::Toile).collect();
        self.dispatch_outcome(document_id, answer, None, None, Vec::new());
    }

    /// Start the PNG export of a Toile board or frame (`toile-import-export`).
    /// The page is recorded now, in one step, and the converter thread
    /// rasterizes it: this thread never waits for the image (`ARCH-098`).
    /// A refusal answers at once, by name.
    pub(crate) fn export_toile_png(
        &mut self,
        document_id: Id<Document>,
        scope: &ambre_toile::message::PngScope,
    ) {
        self.settle_import(document_id);
        let Self {
            docs, export_cx, ..
        } = self;
        let Some(DocState::Toile(state)) = docs.get(&document_id).map(|d| &d.state) else {
            tracing::warn!("Logic: PNG export asked of a document that is not a board");
            return;
        };
        match record_png_of(state, scope, export_cx.as_mut()) {
            Ok(conversion) => self.offload(crate::converter_thread::Job {
                ticket: ambre_bus::next_request(),
                owner: crate::converter_thread::JobOwner::ToilePng(document_id),
                work: crate::converter_thread::Work::Convert(conversion),
            }),
            Err(cause) => {
                let answer = png_file_answer(Err(cause));
                self.dispatch_outcome(
                    document_id,
                    vec![AppEvent::Toile(answer)],
                    None,
                    None,
                    Vec::new(),
                );
            }
        }
    }

    /// Hand the converter thread's answer to a PNG export to its board, as
    /// the file or as the reason there is none. A board closed meanwhile
    /// drops it.
    pub(crate) fn answer_toile_png(
        &mut self,
        document_id: Id<Document>,
        answer: Result<ambre_convert::Converted, ambre_convert::JobFailure>,
    ) {
        if !self.docs.contains_key(&document_id) {
            return;
        }
        let file = match answer {
            Ok(ambre_convert::Converted::File(bytes)) => Ok(bytes),
            Ok(_) => Err(ambre_core::StopCause::ConverterAnswered),
            Err(ambre_convert::JobFailure::Unavailable) => {
                Err(ambre_core::StopCause::ConverterUnavailable)
            }
            Err(ambre_convert::JobFailure::Refused) => Err(ambre_core::StopCause::FileRefused(
                ambre_core::FileRefusal::Unwritable,
            )),
        };
        let answer = png_file_answer(file);
        self.dispatch_outcome(
            document_id,
            vec![AppEvent::Toile(answer)],
            None,
            None,
            Vec::new(),
        );
    }

    /// Draw each of `frames` as a picture at `size` (`toile-presentation`). Each
    /// page is recorded now and rasterized on the converter thread, one job a
    /// frame, so a long deck never holds this thread. A frame that cannot be
    /// drawn answers nothing: the row keeps its placeholder.
    pub(crate) fn picture_slides(
        &mut self,
        document_id: Id<Document>,
        frames: &[Id<ambre_core::id::Frame>],
        (size, theme): (
            ambre_toile::message::SlidePictureSize,
            ambre_toile::message::PageTheme,
        ),
    ) {
        self.settle_import(document_id);
        let Self {
            docs, export_cx, ..
        } = self;
        let Some(DocState::Toile(state)) = docs.get(&document_id).map(|d| &d.state) else {
            return;
        };
        let mut jobs = Vec::with_capacity(frames.len());
        let mut fonts = export_cx.as_mut();
        for frame in frames {
            match record_slide_of(state, frame, (size, theme), fonts.as_deref_mut()) {
                Ok(conversion) => jobs.push(crate::converter_thread::Job {
                    ticket: ambre_bus::next_request(),
                    owner: crate::converter_thread::JobOwner::ToileSlide {
                        document_id,
                        frame: frame.clone(),
                        size,
                        theme,
                    },
                    work: crate::converter_thread::Work::Convert(conversion),
                }),
                Err(cause) => tracing::debug!("Logic: no picture of a slide: {cause:?}"),
            }
        }
        for job in jobs {
            self.offload(job);
        }
    }

    /// Hand a picture of a slide to its board's view. A failure only logs:
    /// the row keeps its placeholder and the next change asks again.
    pub(crate) fn answer_slide_picture(
        &mut self,
        document_id: Id<Document>,
        frame: Id<ambre_core::id::Frame>,
        (size, theme): (
            ambre_toile::message::SlidePictureSize,
            ambre_toile::message::PageTheme,
        ),
        answer: Result<ambre_convert::Converted, ambre_convert::ConvertError>,
    ) {
        if !self.docs.contains_key(&document_id) {
            return;
        }
        let png = match answer {
            Ok(ambre_convert::Converted::File(bytes)) => bytes,
            other => {
                tracing::debug!("Logic: a picture of a slide failed: {:?}", other.err());
                return;
            }
        };
        let event = ToileEvent::SlidePicture {
            frame,
            size,
            theme,
            png,
        };
        self.dispatch_outcome(
            document_id,
            vec![AppEvent::Toile(event)],
            None,
            None,
            Vec::new(),
        );
    }

    /// Write a document to a native `.ambre` file and answer with the bytes
    /// (`ambre-spec-docfile.md`). The second app command this thread serves
    /// itself, and for a reason of its own. The container's header carries the
    /// document's identity. An engine does not know its own; only this
    /// registry, which keyed it, does.
    ///
    /// App-agnostic by construction: one container serves every application
    /// (`DOCFILE-007`), so the only per-app value is the event that carries the
    /// bytes out, which [`DocState::ambre_file_event`] mints.
    pub(super) fn export_ambre_file(&mut self, document_id: Id<Document>) {
        self.settle_import(document_id);
        let Some(answer) = self
            .docs
            .get(&document_id)
            .map(|d| d.state.ambre_file_event(document_id))
        else {
            tracing::warn!("Logic: .ambre export asked of a document that is not open");
            return;
        };
        self.dispatch_outcome(document_id, vec![answer], None, None, Vec::new());
    }

    /// Write a document to a native `.ambre` file **sealed under a passphrase**
    /// and answer with the sealed bytes (`ambre-spec-docfile.md section 5`).
    ///
    /// Three threads and no crypto here: this one writes the plaintext
    /// container exactly as [`export_ambre_file`](Self::export_ambre_file)
    /// does. The Sync worker seals it because cryptography runs nowhere else
    /// (`ARCH-004`), and the browser downloads what comes back. The file name
    /// never leaves this thread -- it waits in `pending_seals` with the id that
    /// will bring the bytes home.
    ///
    /// The passphrase travels as `Confidential<Passphrase>`:
    /// every hop that drops it wipes it, and it prints as nothing in a log
    /// line.
    pub(super) fn export_ambre_file_sealed(
        &mut self,
        document_id: Id<Document>,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) {
        self.settle_import(document_id);
        let Some(doc) = self.docs.get(&document_id) else {
            tracing::warn!("Logic: sealed .ambre export asked of a document that is not open");
            return;
        };
        let Some((filename, plaintext)) = doc.state.ambre_file_bytes(document_id) else {
            // Nothing to seal: a document the engine could not read becomes no
            // file, sealed or not (`TOILE-IO-069`).
            let answer = doc
                .state
                .export_failed_event(ambre_core::StopCause::DocumentUnreadable);
            self.dispatch_outcome(document_id, vec![answer], None, None, Vec::new());
            return;
        };
        let id = ambre_bus::next_request();
        self.pending_seals.insert(
            id,
            crate::PendingSeal {
                document_id,
                filename,
            },
        );
        self.send_to_sync(SyncCommand::Rest {
            id,
            cmd: RestCommand::SealDocFile {
                plaintext: plaintext.into_bytes().into(),
                passphrase,
            },
        });
    }

    /// Turn the Sync worker's answer to a pending seal back into the display
    /// event the owning application surfaces (`DOCFILE-014`). Returns whether
    /// `id` named a pending seal, so the caller can fall through to its other
    /// routes when it did not.
    ///
    /// A document closed while its seal was in flight drops the answer.
    /// Nothing remains to download into, and the bytes go out of scope sealed.
    pub(crate) fn resolve_pending_seal(&mut self, id: Seq<Request>, evt: &RestEvent) -> bool {
        // A passphrase under the floor sealed nothing. The prompt shows why
        // and asks again, so the answer goes on to the UI verbatim. The
        // application raises no failure of its own (`DOCFILE-022`).
        if let RestEvent::DocFileSealRefused { .. } = evt {
            self.pending_seals.remove(&id);
            return false;
        }
        let answer = match evt {
            RestEvent::DocFileSealed { data } => {
                Ok(data.clone().into_role::<ambre_client_core::FileBytes>())
            }
            RestEvent::DocFileSealFailed => Err(ambre_core::StopCause::SealFailed),
            _ => return false,
        };
        let Some(crate::PendingSeal {
            document_id,
            filename,
        }) = self.pending_seals.remove(&id)
        else {
            return false;
        };
        let Some(doc) = self.docs.get(&document_id) else {
            tracing::warn!("Logic: sealed .ambre landed for closed doc {document_id}, dropping");
            return true;
        };
        let event = match answer {
            Ok(data) => doc.state.export_complete_event(filename, data),
            Err(cause) => doc.state.export_failed_event(cause),
        };
        self.dispatch_outcome(document_id, vec![event], None, None, Vec::new());
        true
    }

    /// Drop every pending seal of `document_id` (it closed, or the session
    /// ended): an answer that arrives afterwards has nowhere to go.
    pub(crate) fn forget_pending_seals(&mut self, document_id: Option<Id<Document>>) {
        match document_id {
            Some(document_id) => self
                .pending_seals
                .retain(|_, seal| seal.document_id != document_id),
            None => self.pending_seals.clear(),
        }
    }
}

/// The stem of the name a deck export carries. The board's title is a launcher
/// concern, so the file is named for what it holds, like the SVG export.
const PDF_STEM: &str = "deck";

/// The answer a deck export ends on: the file, or the reason there is none.
pub(crate) fn deck_file_answer(
    file: Result<ambre_core::Payload<ambre_client_core::FileBytes>, ambre_core::StopCause>,
    report: ToileReport,
) -> ToileEvent {
    match file {
        Ok(data) => ToileEvent::Interop(InteropAnswer::ExportReady {
            file: ExportedFile {
                filename: ambre_client_core::ExportFilename::named(
                    PDF_STEM,
                    ambre_client_core::ExportExtension::Pdf,
                ),
                media_type: ambre_core::MediaType::from("application/pdf"),
                data,
            },
            // The deck walk draws every element through the shared surface,
            // so a page holds what the slide holds. A picture drawn without
            // its stored file is counted.
            report,
        }),
        Err(cause) => ToileEvent::Interop(InteropAnswer::failed(
            Direction::Export,
            InteropError::Stopped(cause),
        )),
    }
}

/// The answer a PNG export ends on: the file, or the reason there is none.
pub(crate) fn png_file_answer(
    file: Result<ambre_core::Payload<ambre_client_core::FileBytes>, ambre_core::StopCause>,
) -> ToileEvent {
    match file {
        Ok(data) => ToileEvent::Interop(InteropAnswer::ExportReady {
            file: ExportedFile {
                // Named for what it holds, as the SVG export of the board is.
                filename: ambre_client_core::ExportFilename::named(
                    "board",
                    ambre_client_core::ExportExtension::Png,
                ),
                media_type: ambre_core::MediaType::from("image/png"),
                data,
            },
            // The page walk draws every element through the shared surface,
            // so the image holds what the board shows.
            report: ToileReport::new(Direction::Export, FileFormat::Image),
        }),
        Err(cause) => ToileEvent::Interop(InteropAnswer::failed(
            Direction::Export,
            InteropError::Stopped(cause),
        )),
    }
}

/// The PNG job of `scope`, its page recorded off the board now, or the
/// reason there is none.
#[cfg(feature = "toile-pdf")]
fn record_png_of(
    state: &ToileState,
    scope: &ambre_toile::message::PngScope,
    fonts: Option<&mut parley::FontContext>,
) -> Result<ambre_convert::Conversion, ambre_core::StopCause> {
    use ambre_toile::logic::interop::PngExportError;
    // A race with startup, as for the deck: the next attempt succeeds.
    let fonts = fonts.ok_or(ambre_core::StopCause::FontsLoading)?;
    let request = state.record_png(scope, fonts).map_err(|e| match e {
        PngExportError::Empty => ambre_core::StopCause::NothingToConvert,
        PngExportError::NoFrame => ambre_core::StopCause::SourceGone,
    })?;
    Ok(ambre_convert::Conversion::WritePng {
        document: Box::new(request.document),
        size: request.size,
    })
}

#[cfg(not(feature = "toile-pdf"))]
fn record_png_of(
    _state: &ToileState,
    _scope: &ambre_toile::message::PngScope,
    _fonts: Option<&mut parley::FontContext>,
) -> Result<ambre_convert::Conversion, ambre_core::StopCause> {
    Err(ambre_core::StopCause::NotInBuild)
}

/// The PNG job of one slide's picture, or the reason there is none.
#[cfg(feature = "toile-pdf")]
fn record_slide_of(
    state: &ToileState,
    frame: &Id<ambre_core::id::Frame>,
    (size, theme): (
        ambre_toile::message::SlidePictureSize,
        ambre_toile::message::PageTheme,
    ),
    fonts: Option<&mut parley::FontContext>,
) -> Result<ambre_convert::Conversion, ambre_core::StopCause> {
    let fonts = fonts.ok_or(ambre_core::StopCause::FontsLoading)?;
    let request = state
        .record_slide_png(frame, size, theme, fonts)
        .map_err(|_| ambre_core::StopCause::SourceGone)?;
    Ok(ambre_convert::Conversion::WritePng {
        document: Box::new(request.document),
        size: request.size,
    })
}

#[cfg(not(feature = "toile-pdf"))]
fn record_slide_of(
    _state: &ToileState,
    _frame: &Id<ambre_core::id::Frame>,
    _picture: (
        ambre_toile::message::SlidePictureSize,
        ambre_toile::message::PageTheme,
    ),
    _fonts: Option<&mut parley::FontContext>,
) -> Result<ambre_convert::Conversion, ambre_core::StopCause> {
    Err(ambre_core::StopCause::NotInBuild)
}

/// The recording of the deck, read off the board now, or the reason there is
/// none. Split out of the handler. The build with the export compiled in and
/// the build without differ in one function, not in the routing around it.
#[cfg(feature = "toile-pdf")]
fn record_deck_of(
    state: &ToileState,
    fonts: Option<&parley::FontContext>,
) -> Result<deck_export::Recording, ambre_core::StopCause> {
    if fonts.is_none() {
        // The faces are fetched once at boot and never re-requested, so this is
        // a race with startup, not a dead end: the next attempt succeeds.
        return Err(ambre_core::StopCause::FontsLoading);
    }
    state.record_deck(Default::default()).map_err(|e| {
        tracing::warn!("Logic: the PDF export stopped: {e}");
        pdf_stop_cause(e)
    })
}

#[cfg(not(feature = "toile-pdf"))]
fn record_deck_of(
    _state: &ToileState,
    _fonts: Option<&parley::FontContext>,
) -> Result<deck_export::Recording, ambre_core::StopCause> {
    Err(ambre_core::StopCause::NotInBuild)
}

/// The reason a refused deck export gives the user.
#[cfg(feature = "toile-pdf")]
pub(crate) fn pdf_stop_cause(
    error: ambre_toile::logic::interop::PdfExportError,
) -> ambre_core::StopCause {
    match error {
        ambre_toile::logic::interop::PdfExportError::Empty => {
            ambre_core::StopCause::NothingToConvert
        }
        ambre_toile::logic::interop::PdfExportError::Convert(e) => e.stop_cause(),
    }
}
