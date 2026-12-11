//! A conversion applied one slice per pass of the Logic thread
//! (`features/ambre-spec-prose-import-export.md section 3`).
//!
//! A converter module reads a file, or writes one, in one call. What costs
//! the time is the part that sees the document: an import writes each block,
//! and an export walks each one. So that part runs in slices, and the Logic
//! thread serves the other documents and the view between two of them
//! (`PROSE-IO-048`, `ARCH-030`).
//!
//! An import first checks its whole list against the nesting rule, so a
//! refusal writes nothing (`PROSE-IO-011`). It then writes the list into the
//! document, one commit per slice, in one step of the history
//! (`PROSE-IO-051`). An export walks the top-level blocks, or draws the
//! pages of a PDF, then owes the module call to the converter thread
//! (`ARCH-122`, `ARCH-124`). Each slice short of the end reports its progress
//! (`PROSE-IO-021`, `PROSE-IO-057`).
//!
//! A command that writes the document lands the running conversion first
//! (`PROSE-IO-100`). An edit then never joins the import's undo step, and an
//! export holds the document as it stood when the user asked for it.

use std::collections::HashMap;

use ambre_bus::interop::{ConversionProgress, Direction, InteropAnswer, InteropError, Steps};
use ambre_core::Count;

use super::ProseState;
use super::interop::{ImportAnnotations, ImportOp, ImportWriter, Walk};
use super::print::PrintJob;
use crate::logic::outcome::ProseOutcome;
use crate::message::ProseEvent;
use crate::message::{ConversionReport, ExportFormat};

/// The steps one pass of a running import takes: one operation written into
/// the document is one step. The `import_slice` operation of
/// `benches/instructions.rs` holds one slice to its budget row
/// (`PROSE-IO-099`).
pub(super) const IMPORT_SLICE: Count<Steps> = Count::new(12);

/// The top-level blocks one pass of a running export walks. The
/// `export_slice` operation of `benches/instructions.rs` holds one slice to
/// its budget row (`PROSE-IO-099`).
pub(super) const EXPORT_SLICE: Count<Steps> = Count::new(48);

/// How much of a running conversion one call takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pace {
    /// One slice, so the other documents and the view wait no longer.
    Slice,
    /// Every step left, before what must read the document whole.
    Whole,
}

/// Who exports the delta a call commits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Flush {
    /// The call: it answers the delta it wrote.
    Now,
    /// The command the conversion lands for: its own commit carries both.
    ByCaller,
}

/// The conversion a document is applying one slice per pass.
pub(super) enum Job {
    Import(Box<ImportJob>),
    Export(Box<ExportJob>),
}

/// An import between two slices: the list, what the reader lost, the
/// annotations the last slice writes, and where the write stands.
pub(super) struct ImportJob {
    ops: Vec<ImportOp>,
    report: ConversionReport,
    annotations: Option<ImportAnnotations>,
    writer: ImportWriter,
}

impl ImportJob {
    /// Every step of the import: each operation, written once.
    fn total(&self) -> Count<Steps> {
        Count::<Steps>::of(self.ops.len())
    }

    fn done(&self) -> Count<Steps> {
        self.writer.written()
    }

    fn progress(&self) -> ConversionProgress {
        ConversionProgress::new(Direction::Import, self.done(), self.total())
    }
}

/// An export between two slices: the format asked for, and the walk.
pub(super) struct ExportJob {
    format: ExportFormat,
    stage: ExportStage,
}

/// Where an export stands.
enum ExportStage {
    /// Top-level blocks are left to walk.
    Walking(Box<Walk>),
    /// Pages of a PDF are left to draw.
    Printing(Box<PrintJob>),
}

impl ProseState {
    /// Whether a conversion is still being applied (`PROSE-IO-048`). The
    /// Logic thread reads it to come back to this document without waiting
    /// for a message (`ARCH-030`).
    #[must_use]
    pub fn has_pending_work(&self) -> bool {
        self.conversion.is_some() || !self.queued.is_empty()
    }

    /// Take the next slice of the running conversion, and answer its delta.
    /// The last slice of an export owes its module call to the converter
    /// thread (`ARCH-122`, `ARCH-124`). With nothing running it answers
    /// nothing.
    pub fn resume_conversion(&mut self) -> ProseOutcome {
        let mut outcome = self.run_conversion(Pace::Slice, Flush::Now);
        self.report_history(&mut outcome);
        outcome
    }

    /// Land the rest of the running conversion now, and answer its delta:
    /// before a remote delta merges or the document closes (`ARCH-031`).
    pub fn settle_conversion(&mut self) -> ProseOutcome {
        let mut outcome = self.run_conversion(Pace::Whole, Flush::Now);
        self.report_history(&mut outcome);
        outcome
    }

    /// Land the rest of the running conversion before a command, without
    /// exporting its delta: the command's own commit carries it. An export
    /// walks to its end and owes its module call. Answers the events of the
    /// landing, or `None` when nothing ran.
    pub(super) fn land_conversion(&mut self) -> Option<Vec<ProseEvent>> {
        self.conversion.as_ref()?;
        Some(self.run_conversion(Pace::Whole, Flush::ByCaller).display)
    }

    /// Carry what [`Self::land_conversion`] answered into the outcome of the
    /// command it ran for. A command that committed nothing exports the
    /// landing's delta here (`PROSE-IO-100`).
    pub(super) fn carry_landed(
        &mut self,
        landed: Option<Vec<ProseEvent>>,
        mut outcome: ProseOutcome,
    ) -> ProseOutcome {
        let Some(mut landed) = landed else {
            return outcome;
        };
        let mut front = Vec::new();
        if outcome.update.is_none() {
            let flushed = self.commit_with(Vec::new());
            outcome.update = flushed.update;
            front = flushed.display;
        }
        front.append(&mut landed);
        front.append(&mut outcome.display);
        outcome.display = front;
        outcome
    }

    /// Start an import of `ops` after the last block, and take its first
    /// slice. A list of no operation completes at once. A list the nesting
    /// rule refuses answers the refusal and writes nothing (`PROSE-IO-011`).
    pub(super) fn start_import(
        &mut self,
        ops: Vec<ImportOp>,
        report: ConversionReport,
        annotations: Option<ImportAnnotations>,
    ) -> ProseOutcome {
        if ops.is_empty() {
            return ProseOutcome::display_only(vec![ProseEvent::Interop(
                InteropAnswer::ImportCompleted { report },
            )]);
        }
        if let Err(refused) = Self::check_import(&ops) {
            return refused;
        }
        // The writes that follow are one step of the history, however many
        // commits they take. The steps before it stay aside, so a refusal
        // gives them back (`PROSE-IO-120`).
        let writer = ImportWriter::start(self);
        self.history.hold();
        self.conversion = Some(Job::Import(Box::new(ImportJob {
            ops,
            report,
            annotations,
            writer,
        })));
        self.run_conversion(Pace::Slice, Flush::Now)
    }

    /// Start an export to `format`, and take its first slice. It writes
    /// nothing to the document (`PROSE-IO-017`).
    pub(super) fn start_export(&mut self, format: ExportFormat) -> ProseOutcome {
        // The pictures come first, through the media flow; a document with
        // none starts at once (`PROSE-IO-007`).
        let waited = self.fetch_pictures(format);
        if self.conversion.is_none() {
            return waited;
        }
        let mut outcome = self.run_conversion(Pace::Slice, Flush::Now);
        let mut display = waited.display;
        display.append(&mut outcome.display);
        outcome.display = display;
        outcome
    }

    /// Set up the walk of an export to `format` over the pictures `fetched`.
    /// The first slice is the caller's.
    pub(super) fn start_export_on(
        &mut self,
        format: ExportFormat,
        fetched: HashMap<
            ambre_core::Validated<ambre_core::ContentHash>,
            ambre_core::Payload<ambre_core::MediaBytes>,
        >,
    ) -> ProseOutcome {
        let stage = match &format {
            ExportFormat::Pdf(options) => match self.print_start(options, fetched) {
                Ok(job) => ExportStage::Printing(Box::new(job)),
                Err(e) => {
                    return ProseOutcome::display_only(vec![ProseEvent::Interop(
                        InteropAnswer::failed(Direction::Export, e),
                    )]);
                }
            },
            _ => {
                let mut walk = self.walk_start();
                walk.maps.pictures = fetched;
                ExportStage::Walking(Box::new(walk))
            }
        };
        self.conversion = Some(Job::Export(Box::new(ExportJob { format, stage })));
        ProseOutcome::nothing()
    }

    fn run_conversion(&mut self, pace: Pace, flush: Flush) -> ProseOutcome {
        if self.conversion.is_none()
            && let Some(next) = self.queued.pop_front()
        {
            // A conversion whose media answered while another ran starts
            // now, and this call takes its first slice.
            let started = self.start_queued(next);
            if self.conversion.is_none() {
                return started;
            }
        }
        let Some(job) = self.conversion.take() else {
            return ProseOutcome::nothing();
        };
        match job {
            Job::Import(job) => self.run_import(*job, pace, flush),
            Job::Export(job) => self.run_export(*job, pace),
        }
    }

    /// Take `pace` of a running import. A slice short of the end reports its
    /// progress, and the last one answers the report.
    fn run_import(&mut self, mut job: ImportJob, pace: Pace, flush: Flush) -> ProseOutcome {
        let room = match pace {
            Pace::Slice => IMPORT_SLICE,
            Pace::Whole => job.total(),
        };
        // The check of the list passed, so only an error of the CRDT engine
        // refuses here, and no input is known to raise one. The slices
        // already sent are taken back (`PROSE-IO-112`).
        let wrote = match self.write_ops(&mut job.writer, &mut job.ops, room) {
            Ok(taken) => taken > Count::ZERO,
            Err(_) => return self.withdraw_import(flush, &job.writer, job.annotations.as_ref()),
        };
        if job.done() < job.total() {
            let progress = ProseEvent::Interop(InteropAnswer::Progress(job.progress()));
            self.conversion = Some(Job::Import(Box::new(job)));
            return if wrote {
                self.commit_slice(vec![progress])
            } else {
                ProseOutcome::display_only(vec![progress])
            };
        }
        let ImportJob {
            report,
            annotations,
            mut writer,
            ..
        } = job;
        let anchors = match self.finish_write(&mut writer) {
            Ok(anchors) => anchors,
            Err(_) => return self.withdraw_import(flush, &writer, annotations.as_ref()),
        };
        let mut display = vec![ProseEvent::Interop(InteropAnswer::ImportCompleted {
            report,
        })];
        if let Some(annotations) = annotations.as_ref().filter(|a| !a.is_empty()) {
            if self.write_annotations(annotations, &anchors).is_err() {
                return self.withdraw_import(flush, &writer, Some(annotations));
            }
            display.push(ProseEvent::CommentsUpdated {
                threads: crate::logic::document::comment::threads(&self.doc, &self.roots),
            });
            display.push(self.suggestions_event());
        }
        let outcome = match flush {
            Flush::Now => self.commit_with(display),
            Flush::ByCaller => {
                self.doc.commit();
                ProseOutcome::display_only(display)
            }
        };
        self.history.release();
        outcome
    }

    /// Take `pace` of a running export. A slice short of the end of the walk
    /// or of the pages reports its progress. Once the walk ended, the form
    /// leaves for the converter thread (`ARCH-122`). Once the last page is
    /// drawn, the pages leave for it (`ARCH-124`). An export writes nothing
    /// to the document, so it flushes nothing.
    fn run_export(&mut self, mut job: ExportJob, pace: Pace) -> ProseOutcome {
        match &mut job.stage {
            ExportStage::Walking(walk) => {
                let room = match pace {
                    Pace::Slice => EXPORT_SLICE,
                    Pace::Whole => walk.total(),
                };
                self.walk_roots(walk, room);
                if walk.walked() < walk.total() {
                    let progress =
                        ConversionProgress::new(Direction::Export, walk.walked(), walk.total());
                    self.conversion = Some(Job::Export(Box::new(job)));
                    return ProseOutcome::display_only(vec![ProseEvent::Interop(
                        InteropAnswer::Progress(progress),
                    )]);
                }
                let ExportStage::Walking(walk) = job.stage else {
                    return ProseOutcome::nothing();
                };
                // The form leaves for the converter thread, so the walk ends
                // the conversion of this document (`ARCH-122`).
                self.ask_write(job.format, walk.ir)
            }
            ExportStage::Printing(print) => {
                match pace {
                    Pace::Slice => self.print_slice(print),
                    Pace::Whole => {
                        let room = print.total();
                        self.print_pages(print, room);
                    }
                }
                if print.printed() < print.total() {
                    let progress =
                        ConversionProgress::new(Direction::Export, print.printed(), print.total());
                    self.conversion = Some(Job::Export(Box::new(job)));
                    return ProseOutcome::display_only(vec![ProseEvent::Interop(
                        InteropAnswer::Progress(progress),
                    )]);
                }
                let ExportStage::Printing(print) = job.stage else {
                    return ProseOutcome::nothing();
                };
                // The pages leave for the converter thread, so the last page
                // ends the conversion of this document (`ARCH-124`).
                let (document, report) = print.finish();
                self.ask_print(job.format, document, report)
            }
        }
    }
}

impl ProseState {
    /// Commit one slice of an import and answer its delta, as
    /// [`Self::commit_with`] does. The anchors and the root are left to the
    /// last slice: each reads the whole document, and a slice reads only
    /// what it writes.
    /// Take back every write of an import the document refused midway, and
    /// answer the refusal (`PROSE-IO-112`).
    ///
    /// The slices already committed were sent to the peers, so a rollback of
    /// the local state alone would leave them on every other screen. The
    /// inverse of the import's history step commits instead, under the
    /// replay origin, and leaves as a delta like any other. No redo writes
    /// the partial import again.
    ///
    /// A history may hold no step of the import, and then takes nothing
    /// back. A commit it cannot replay cleared it, or a peer's change ended
    /// the step. The import then takes back what `writer` and `annotations`
    /// wrote, from the record the writer kept (`PROSE-IO-113`).
    ///
    /// Either way the history then stands as it did before the import
    /// (`PROSE-IO-120`). The steps before it undo again, and no step of the
    /// import stays.
    fn withdraw_import(
        &mut self,
        flush: Flush,
        writer: &ImportWriter,
        annotations: Option<&ImportAnnotations>,
    ) -> ProseOutcome {
        // The writes the refused slice left pending join the import's step,
        // so the inverse takes them back with the rest.
        self.doc.commit();
        let withdrawn = self.history.withdraw(&self.doc);
        let replay = ambre_core::crdt::CommitOrigin::Recorded.as_str();
        let taken_back = match withdrawn {
            ambre_crdt::history::Replayed::Step => Ok(()),
            ambre_crdt::history::Replayed::Nothing => {
                let taken_back = self.take_back_import(writer, annotations);
                self.doc.set_next_commit_origin(replay);
                self.doc.commit();
                taken_back
            }
        };
        self.doc.set_next_commit_origin(replay);
        self.doc.commit();
        self.history.restore();
        if let Err(e) = taken_back {
            tracing::warn!("Prose: a refused import was not taken back whole: {e:?}");
            // A write of the import stays, so a step before it is no longer
            // the last thing this peer did.
            self.history.clear();
        }
        let mut display = Vec::new();
        if self.may_need_repair() {
            display = self.regrow_root();
            self.doc.set_next_commit_origin(replay);
            self.doc.commit();
        }
        display.push(ProseEvent::Interop(InteropAnswer::failed(
            Direction::Import,
            InteropError::Stopped(ambre_core::StopCause::WriteRefused),
        )));
        match flush {
            Flush::Now => self.commit_slice(display),
            Flush::ByCaller => ProseOutcome::display_only(display),
        }
    }

    fn commit_slice(&mut self, mut display: Vec<ProseEvent>) -> ProseOutcome {
        self.doc.commit();
        let update = self.flush_delta();
        if let Some(delta) = update.clone() {
            display.insert(
                0,
                ProseEvent::DocUpdated {
                    payload: ambre_core::LoroPayload::Delta(delta),
                },
            );
        }
        if let Some(moved) = self.text_changed(super::catchup::ChangeSource::Command) {
            display.insert(usize::from(update.is_some()), moved);
        }
        ProseOutcome {
            display,
            update,
            ephemeral: None,
        }
    }
}

/// The test seam of `PROSE-IO-112`: an engine error no input is known to
/// raise, struck at one step of the write. It never compiles outside a test.
#[cfg(test)]
pub(super) mod fault {
    use std::cell::Cell;

    use ambre_bus::interop::Steps;
    use ambre_core::Count;

    thread_local! {
        /// The step the next import on this thread fails at, if any. Each
        /// test runs on a thread of its own, so no test arms another's.
        static AT: Cell<Option<Count<Steps>>> = const { Cell::new(None) };
    }

    /// Fail the write of the operation at `at`, counted from the first.
    pub(in crate::logic) fn arm(at: Count<Steps>) {
        AT.with(|cell| cell.set(Some(at)));
    }

    /// Whether the write of the next operation, after `written` of them,
    /// fails.
    pub(in crate::logic) fn strikes(written: Count<Steps>) -> bool {
        AT.with(|cell| cell.get() == Some(written))
    }

    thread_local! {
        /// Whether the next import on this thread fails once its threads
        /// are written, before its suggestions.
        static AFTER_THREADS: Cell<bool> = const { Cell::new(false) };
    }

    /// Fail the next import once its threads are written.
    pub(in crate::logic) fn arm_after_threads() {
        AFTER_THREADS.with(|cell| cell.set(true));
    }

    /// Whether the import fails once its threads are written.
    pub(in crate::logic) fn strikes_after_threads() -> bool {
        AFTER_THREADS.with(Cell::get)
    }
}

/// The unit tests of the `sliced` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "sliced_tests.rs"]
mod tests;
