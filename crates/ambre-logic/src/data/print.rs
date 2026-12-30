//! The print of a Trame sheet: its start, its slices and its landing.

use super::*;

impl LogicState {
    /// Start a sheet's PDF export (`ARCH-030`). The pages are cut now,
    /// and each later pass of the loop draws one. A running import or an
    /// earlier export lands whole first. A refusal answers at once, by name.
    pub(crate) fn start_trame_print(
        &mut self,
        document_id: Id<Document>,
        options: ambre_trame::message::PdfExport,
    ) {
        self.settle_import(document_id);
        let fonts_ready = self.export_cx.is_some();
        let Some(DocState::Trame(state)) = self.docs.get_mut(&document_id).map(|d| &mut d.state)
        else {
            tracing::warn!("Logic: sheet PDF export asked of a document that is not a workbook");
            return;
        };
        // The faces are fetched once at boot, so a missing context is a race
        // with startup: the next attempt succeeds.
        let started = if fonts_ready {
            state.print_start(options)
        } else {
            Err(ambre_core::StopCause::FontsLoading)
        };
        if let Err(cause) = started {
            let answer = ambre_trame::TrameEvent::Interop(InteropAnswer::failed(
                Direction::Export,
                InteropError::Stopped(cause),
            ));
            self.dispatch_outcome(
                document_id,
                vec![AppEvent::Trame(answer)],
                None,
                None,
                Vec::new(),
            );
        }
        // The pictures of the sheet come before its pages.
        self.flush_trame_media(document_id);
    }

    /// Record the picture of one chart now, and leave its pixels to the
    /// converter thread (`CHART-048`). It writes nothing (`CHART-049`).
    pub(crate) fn start_chart_picture(
        &mut self,
        document_id: Id<Document>,
        picture: &ambre_trame::message::ChartPicture,
    ) {
        let Self {
            docs, export_cx, ..
        } = self;
        let Some(DocState::Trame(state)) = docs.get_mut(&document_id).map(|d| &mut d.state) else {
            return;
        };
        let started = match export_cx.as_mut() {
            Some(font_cx) => state.picture_start(picture, font_cx),
            None => Err(ambre_core::StopCause::FontsLoading),
        };
        if let Err(cause) = started {
            let answer = ambre_trame::message::export_stopped(Some(picture.to), cause);
            let answer = answer.into_iter().map(AppEvent::Trame).collect();
            self.dispatch_outcome(document_id, answer, None, None, Vec::new());
        }
        self.offload_trame_files(document_id);
    }

    /// As [`start_chart_picture`](Self::start_chart_picture), for a chart of a
    /// board.
    pub(crate) fn start_board_picture(
        &mut self,
        document_id: Id<Document>,
        picture: &ambre_toile::message::ChartPicture,
    ) {
        self.settle_import(document_id);
        let Self {
            docs, export_cx, ..
        } = self;
        let Some(DocState::Toile(state)) = docs.get_mut(&document_id).map(|d| &mut d.state) else {
            return;
        };
        let started = match export_cx.as_mut() {
            Some(font_cx) => state.picture_start(picture, font_cx),
            None => Err(ambre_core::StopCause::FontsLoading),
        };
        if let Err(cause) = started {
            let answer = ambre_toile::picture_stopped(picture.to, cause).display;
            let answer = answer.into_iter().map(AppEvent::Toile).collect();
            self.dispatch_outcome(document_id, answer, None, None, Vec::new());
        }
        self.offload_toile_files(document_id);
    }

    /// Walk `pace` of a sheet's running PDF export, through the export
    /// context, and fan out what it answers. The write of the file leaves for
    /// the converter thread, and the Logic thread never waits for it
    /// (`ARCH-124`). The export writes nothing, so no slice carries a delta
    /// (`PDF-002`).
    pub(crate) fn run_trame_print(
        &mut self,
        document_id: Id<Document>,
        pace: ambre_trame::PrintPace,
    ) {
        let Self {
            docs, export_cx, ..
        } = self;
        let Some(DocState::Trame(state)) = docs.get_mut(&document_id).map(|d| &mut d.state) else {
            return;
        };
        if !state.is_printing() {
            return;
        }
        let outcome = match export_cx.as_mut() {
            Some(font_cx) => state.print_slice(font_cx, pace),
            None => state.print_stop(ambre_core::StopCause::FontsLoading),
        };
        // The last page owes the write of the file (`ARCH-124`).
        self.dispatch_trame_outcome(document_id, outcome);
    }

    /// Land a sheet's running PDF export whole, now: before a command that
    /// could change what a page shows, a remote delta, or a close.
    pub(crate) fn settle_trame_print(&mut self, document_id: Id<Document>) {
        self.run_trame_print(document_id, ambre_trame::PrintPace::Whole);
    }
}
