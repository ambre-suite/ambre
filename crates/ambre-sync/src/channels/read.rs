//! The cursors this session moves are owed to the relay and sent together
//! (the Murmure unread spec, `SYNC-269`).

use super::*;

impl SyncState {
    /// The sequence number a read of `document_id` reaches: the last one this
    /// worker delivered to the Logic thread.
    ///
    /// `None` when the document is not open, holds nothing, or holds updates
    /// in quarantine. Those are sequenced and not shown, and a cursor moved
    /// past them would skip them. The cursor then stays where it was, which
    /// leaves the channel unread rather than read too far.
    pub(crate) fn read_up_to(&self, document_id: Id<Document>) -> Option<Seq<Relay>> {
        let doc = self.documents.get(&document_id)?;
        (doc.last_seq.get() > 0 && doc.quarantine_len().is_zero()).then_some(doc.last_seq)
    }

    /// Move the cursors of one channel to its latest message (the Murmure
    /// unread spec). Each live segment moves to what this worker delivered.
    /// Each final segment no longer changes, so it moves to the relay's last
    /// number.
    pub(crate) fn handle_mark_read(&mut self, live: &[Id<Segment>], finals: Vec<Id<Segment>>) {
        let cursors: Vec<(Id<Document>, Seq<Relay>)> = live
            .iter()
            .map(Id::<Segment>::document_id)
            .filter_map(|document_id| self.read_up_to(document_id).map(|seq| (document_id, seq)))
            .collect();
        if self.event_tx.is_none() {
            crate::log::warning!("Sync: no relay on this transport, the read cursors stay");
            return;
        }
        self.owe_cursors(cursors);
        if finals.is_empty() {
            return;
        }
        let url = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base)
            .route("/read-cursors/mark-read");
        let auth = self.auth_context();
        crate::spawn(async move {
            let body = http::MarkReadRequest {
                documents: Some(finals.iter().map(Id::<Segment>::document_id).collect()),
            };
            if let Err(e) = http::post_json_auth_ok(&url, &body, auth).await {
                crate::log::warning!("Sync: read cursors of the final segments not moved: {e}");
            }
        });
    }

    /// Move each listed cursor to the number Logic chose, back as well as
    /// forward: marking a message unread (the Murmure unread spec). No other
    /// cursor moves.
    pub(crate) fn handle_move_read_cursors(&mut self, cursors: Vec<(Id<Segment>, Seq<Relay>)>) {
        self.move_cursors(
            cursors
                .into_iter()
                .map(|(segment, seq)| (segment.document_id(), seq))
                .collect(),
        );
    }

    /// Move the cursor of one thread to what this worker delivered on it
    /// (the Murmure threads spec). A thread not open, empty or holding a
    /// quarantine keeps its cursor, so a reply is never read too far.
    pub(crate) fn handle_mark_thread_read(&mut self, thread: Id<Document>) {
        match self.read_up_to(thread) {
            Some(seq) => self.move_cursors(vec![(thread, seq)]),
            None => crate::log::warning!(
                "Sync: thread {thread} has nothing delivered, its cursor stays"
            ),
        }
    }

    fn move_cursors(&mut self, cursors: Vec<(Id<Document>, Seq<Relay>)>) {
        if self.event_tx.is_none() {
            crate::log::warning!("Sync: no relay on this transport, the read cursors stay");
            return;
        }
        self.owe_cursors(cursors);
    }

    /// Owe the relay `cursors`, and start the period that sends them unless
    /// one runs (`SYNC-269`).
    fn owe_cursors(&mut self, cursors: Vec<(Id<Document>, Seq<Relay>)>) {
        if self.owed_cursors.owe(cursors) == crate::cursors::Period::Idle {
            self.arm_event_timer(SyncEvent::CursorsDue, crate::cursors::CURSOR_PERIOD);
        }
    }

    /// The period of the cursors owed ended: move each, one request per
    /// document (`SYNC-269`).
    pub(crate) fn send_owed_cursors(&mut self) {
        let cursors = self.owed_cursors.take();
        if cursors.is_empty() {
            return;
        }
        let base = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        crate::spawn(async move {
            put_cursors(&base, cursors, auth).await;
        });
    }

    /// Move every cursor of the user to its last number (the Murmure unread
    /// spec). Then fetch the activity answer, so the sidebar clears from the
    /// relay's word.
    pub(crate) fn handle_mark_all_read(&self) {
        self.fetch_activity(ActivityFetch::MarkAllReadFirst);
    }

    /// Ask the relay which channel documents hold something new (`SRV-109`).
    pub(crate) fn handle_fetch_activity(&self) {
        self.fetch_activity(ActivityFetch::Plain);
    }

    fn fetch_activity(&self, fetch: ActivityFetch) {
        let Some(tx) = self.event_tx.clone() else {
            crate::log::warning!("Sync: no relay on this transport, no activity answer");
            if fetch == ActivityFetch::MarkAllReadFirst {
                self.mark_all_read_failed(ambre_bus::ApiFailure::Local(
                    ambre_core::LocalFailure::NoRelay,
                ));
            }
            return;
        };
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let auth = self.auth_context();
        crate::spawn(async move {
            let base = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base);
            let result = read_activity(&base, fetch, auth).await;
            let _ = tx.send(SyncEvent::ActivityFetched { fetch, result });
        });
    }

    /// The answer of [`fetch_activity`](Self::fetch_activity), on the Sync
    /// loop. A failure leaves the marks the view holds, and says so in the log.
    /// The user who asked for everything read hears of either end.
    pub(crate) fn activity_fetched(
        &self,
        fetch: ActivityFetch,
        result: Result<Vec<DocumentActivity>, http::HttpError>,
    ) {
        match (result, fetch) {
            (Ok(documents), ActivityFetch::Plain) => {
                self.send_to_logic(LogicEvent::ChannelActivity { documents });
            }
            (Ok(documents), ActivityFetch::MarkAllReadFirst) => {
                self.send_to_logic(LogicEvent::ChannelActivity { documents });
                self.send_to_logic(LogicEvent::EverythingRead);
            }
            (Err(error), ActivityFetch::Plain) => {
                crate::log::warning!("Sync: activity answer failed: {error}");
            }
            (Err(error), ActivityFetch::MarkAllReadFirst) => {
                self.mark_all_read_failed(error.failure());
            }
        }
    }

    fn mark_all_read_failed(&self, failure: ambre_core::ApiFailure) {
        self.send_to_logic(LogicEvent::ApiError {
            id: None,
            request: ambre_bus::ApiRequest::MarkAllRead,
            failure,
        });
    }
}

/// The activity answer of the relay, after the move of every cursor when
/// `fetch` asks for one. A refused move reads no activity: nothing moved.
async fn read_activity(
    base: &crate::http::Url<crate::http::ApiRoot>,
    fetch: ActivityFetch,
    auth: http::AuthContext,
) -> Result<Vec<DocumentActivity>, http::HttpError> {
    if fetch == ActivityFetch::MarkAllReadFirst {
        let body = http::MarkReadRequest { documents: None };
        let url = base.route("/read-cursors/mark-read");
        http::post_json_auth_ok(&url, &body, auth.clone()).await?;
    }
    http::get_json_auth::<http::ActivityResponse>(&base.route("/activity"), auth)
        .await
        .map(|resp| activity_of(&resp.documents))
}

/// Move each cursor to its number, one request per document. A refused move
/// leaves that cursor where it was and says so in the log.
async fn put_cursors(
    base: &crate::http::Url<crate::http::ApiRoot>,
    cursors: Vec<(Id<Document>, Seq<Relay>)>,
    auth: http::AuthContext,
) {
    for (document_id, seq) in cursors {
        let url = base.route(format!("/documents/{document_id}/read-cursor"));
        let body = http::ReadCursorRequest { seq };
        if let Err(e) = http::put_json_auth(&url, &body, auth.clone()).await {
            crate::log::warning!("Sync: read cursor of {document_id} not moved: {e}");
        }
    }
}

/// The activity answer, as the bus carries it. One row the client cannot
/// read refused the whole answer when it was read, as a listing does.
pub(crate) fn activity_of(entries: &[http::ActivityEntry]) -> Vec<DocumentActivity> {
    entries
        .iter()
        .map(|e| DocumentActivity {
            channel_id: e.channel_id,
            document_id: e.document_id,
            kind: e.kind,
            active: e.active,
            read: e.read,
            last: e.last,
        })
        .collect()
}
