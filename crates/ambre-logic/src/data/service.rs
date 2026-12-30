//! The lowering of each service request, and the routing of its answer or its
//! error back to the document.

use super::*;

impl LogicState {
    /// Lower one [`ToileRequest`] into the `(Seq<Request>, RestCommand)` pair the
    /// Sync plane expects, filling in the `document_id` the engine cannot name.
    /// The `Seq<Request>` is the one Toile allocated -- it owns the correlation.
    /// A request the converter thread serves lowers to nothing here.
    pub(super) fn lower_request(
        &self,
        document_id: Id<Document>,
        request: ToileRequest,
    ) -> Option<(Seq<Request>, RestCommand)> {
        let document_id = self.home_of(document_id);
        match request {
            ToileRequest::UploadMedia { id, data } => {
                Some((id, RestCommand::UploadMedia { document_id, data }))
            }
            ToileRequest::DownloadMedia { id, content_hash } => Some((
                id,
                RestCommand::DownloadMedia {
                    document_id,
                    content_hash,
                },
            )),
            ToileRequest::DecodePicture { .. } => None,
        }
    }

    /// Feed a service-plane response routed back to a document
    /// (`toile-media`) into its engine and fan the resulting outcome out.
    /// Only a Toile document issues service requests, so a route pointing at any
    /// other state is a bug; we log and drop rather than panic. The engine
    /// silently ignores an id it no longer tracks (import undone / doc reopened).
    pub(crate) fn route_service_event(
        &mut self,
        document_id: Id<Document>,
        id: Seq<Request>,
        evt: RestEvent,
    ) {
        // A stored file a deck export asked for
        // (`ambre-spec-toile-pdf-export.md section 3`). Any answer other than
        // the opened bytes leaves the picture to its thumbnail.
        if self.deck_fetch_owed(document_id, id).is_some() {
            let data = match evt {
                RestEvent::MediaDownloaded { data, .. } => Some(data),
                _ => None,
            };
            self.answer_deck_fetch(document_id, id, data);
            return;
        }
        self.settle_before_media(document_id, id);
        let Some(doc) = self.docs.get_mut(&document_id) else {
            tracing::warn!("Logic: routed RestEvent for closed doc {document_id}, dropping");
            return;
        };
        // A picture's bytes or address, answered to the Prose document that
        // asked (`features/ambre-spec-prose-images.md section 3`).
        if let DocState::Prose(state) = &mut doc.state {
            if let Some(outcome) = state.handle_media_event(id, evt) {
                self.dispatch_prose_media(document_id, outcome);
            }
            return;
        }
        if let DocState::Trame(state) = &mut doc.state {
            if let Some(outcome) = state.handle_media_answer(id, Some(evt)) {
                self.dispatch_trame_outcome(document_id, outcome);
            }
            return;
        }
        let DocState::Toile(state) = &mut doc.state else {
            tracing::warn!("Logic: routed RestEvent for non-Toile doc {document_id}, dropping");
            return;
        };
        let outcome = state.handle_service_event(id, evt);
        self.dispatch_outcome(
            document_id,
            outcome.display.into_iter().map(AppEvent::Toile).collect(),
            outcome.update,
            outcome.ephemeral,
            outcome.requests,
        );
    }

    /// Feed a correlated service-plane failure back into a document's engine
    /// (`toile-media`): a failed media upload aborts its pending import.
    pub(crate) fn route_service_error(
        &mut self,
        document_id: Id<Document>,
        id: Seq<Request>,
        failure: ambre_bus::ApiFailure,
    ) {
        // A stored file the Sync worker could not fetch or open: a blob the
        // relay altered, or one no key of the chain opens. The picture goes
        // out from its thumbnail, counted in the report.
        if self.deck_fetch_owed(document_id, id).is_some() {
            tracing::debug!("Logic: a deck export's stored file failed: {failure:?}");
            self.answer_deck_fetch(document_id, id, None);
            return;
        }
        self.settle_before_media(document_id, id);
        let Some(doc) = self.docs.get_mut(&document_id) else {
            tracing::warn!("Logic: routed ApiError for closed doc {document_id}, dropping");
            return;
        };
        // A picture the Sync worker did not store or serve: the reason stays
        // here, and the document holds the failure by its kind alone.
        if let DocState::Prose(state) = &mut doc.state {
            tracing::debug!("Logic: a Prose picture request failed: {failure:?}");
            if let Some(outcome) = state.handle_media_error(id) {
                self.dispatch_prose_media(document_id, outcome);
            }
            return;
        }
        if let DocState::Trame(state) = &mut doc.state {
            if let Some(outcome) = state.handle_media_answer(id, None) {
                self.dispatch_trame_outcome(document_id, outcome);
            }
            return;
        }
        let DocState::Toile(state) = &mut doc.state else {
            tracing::warn!("Logic: routed ApiError for non-Toile doc {document_id}, dropping");
            return;
        };
        let outcome = state.handle_service_error(id, failure);
        self.dispatch_outcome(
            document_id,
            outcome.display.into_iter().map(AppEvent::Toile).collect(),
            outcome.update,
            outcome.ephemeral,
            outcome.requests,
        );
    }
}
