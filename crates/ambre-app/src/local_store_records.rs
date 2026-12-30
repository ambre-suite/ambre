//! The records of the store that are no copy: the session rows, the ledger
//! row, the pins and every other sealed record (`RESID-036` to `RESID-044`).

use super::*;

impl LocalStore {
    /// Seal the session `peer` opened on `id` with `nonce`, and write it under
    /// the tag of the document and of the session (`RESID-044`). At the boot
    /// document, the copy comes back once the row is written. The queue holds
    /// every later write until then (`RESID-055`).
    pub(super) fn keep_session(
        &self,
        id: Id<Document>,
        tag: FixedBytes<RowTag>,
        peer: ambre_core::PeerId,
        nonce: FixedBytes<ambre_core::SessionNonce>,
    ) {
        let boot = self.inner.boot.get().is_some_and(|(_, boot)| boot == id);
        let this = self.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let session = this
                .inner
                .vault
                .tagged(vec![RowLabel::Session(id, peer)])
                .await
                .and_then(|tags| tags.first().copied());
            let place = RowPlace::Record(RecordRow::Session, tag);
            let sealed = this
                .inner
                .vault
                .sealed(place, store_rows::session_row(peer, &nonce))
                .await;
            let kept = match (session, sealed) {
                (Some(session), Some(sealed)) => this
                    .inner
                    .store
                    .save_session(&tag, &session, &sealed)
                    .await
                    .unwrap_or(Commit::Lost),
                _ => Commit::Lost,
            };
            this.session_settled(id, kept);
            if boot {
                this.inner.boot_identity.set(Identity::Adopted);
                this.restore_boot();
            }
        });
    }

    /// The session row of `id` is durable or lost: the writes behind it go.
    pub(super) fn session_settled(&self, id: Id<Document>, kept: Commit) {
        if kept == Commit::Lost {
            tracing::warn!("Persistence: a session row did not land");
            self.inner.lost.borrow_mut().insert(id);
        }
        self.inner.queue.borrow_mut().session_kept();
        self.flush();
    }

    /// Drop the session row of `peer` on `id`: the relay holds the session
    /// whole.
    pub(super) fn forget_session(
        &self,
        id: Id<Document>,
        tag: FixedBytes<RowTag>,
        peer: ambre_core::PeerId,
    ) {
        let this = self.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let session = this
                .inner
                .vault
                .tagged(vec![RowLabel::Session(id, peer)])
                .await
                .and_then(|tags| tags.first().copied());
            if let Some(session) = session {
                this.inner.store.forget_session(&tag, &session);
            }
        });
    }

    /// Seal `plaintext` as the record `row` under `tag`, and write it once
    /// sealed. A record no session seals is dropped.
    pub(super) fn keep_record(
        &self,
        row: RecordRow,
        tag: FixedBytes<RowTag>,
        plaintext: Confidential<Plaintext>,
        keep: Keep,
    ) {
        let store = self.inner.store.clone();
        self.inner.vault.seal(
            RowPlace::Record(row, tag),
            plaintext,
            move |sealed| match sealed {
                Some(sealed) => store.put_record(row, &tag, &sealed, keep),
                None => tracing::warn!("Persistence: no session seals the {row:?} record"),
            },
        );
    }

    /// Seal and write the ledger row of `id`. Only the latest row of a
    /// document lands, and none once its copy left.
    pub(super) fn save_ledger(
        &self,
        id: Id<Document>,
        tag: FixedBytes<RowTag>,
        row: Confidential<Plaintext>,
    ) {
        let number = self.inner.next_ledger_seal.get().next();
        self.inner.next_ledger_seal.set(number);
        self.inner.ledger_seals.borrow_mut().insert(id, number);
        let this = self.clone();
        self.inner.vault.seal(
            RowPlace::Record(RecordRow::Ledger, tag),
            row,
            move |sealed| {
                let latest = this.inner.ledger_seals.borrow().get(&id) == Some(&number);
                if !latest {
                    return;
                }
                this.inner.ledger_seals.borrow_mut().remove(&id);
                if let Some(sealed) = sealed {
                    this.inner
                        .store
                        .put_record(RecordRow::Ledger, &tag, &sealed, Keep::Latest);
                }
            },
        );
    }

    /// Pin `keys` for the contact `user`, sealed under the tag of that
    /// contact (`RESID-038`). Answers once the pin is durable, or lost: the
    /// invite it vouches for leaves after it (`CHROME-052`).
    pub(crate) async fn save_pin(&self, user: Id<User>, keys: &RecipientKeys) -> Commit {
        let vault = &self.inner.vault;
        let Some(tag) = vault
            .tagged(vec![RowLabel::Contact(user)])
            .await
            .and_then(|tags| tags.first().copied())
        else {
            tracing::warn!("Persistence: no session tags the pin, it is dropped");
            return Commit::Lost;
        };
        let place = RowPlace::Record(RecordRow::Pin, tag);
        let Some(sealed) = vault.sealed(place, store_rows::pin_row(keys)).await else {
            tracing::warn!("Persistence: no session seals the pin, it is dropped");
            return Commit::Lost;
        };
        self.inner
            .store
            .put_record_committed(RecordRow::Pin, &tag, &sealed, Keep::Latest)
            .await
            .unwrap_or(Commit::Lost)
    }

    /// The keys pinned for the contact `user`, or `None` for no pin, a pin
    /// that does not open, or a locked store (`RESID-038`).
    pub(crate) async fn load_pin(&self, user: Id<User>) -> Option<RecipientKeys> {
        let vault = &self.inner.vault;
        let tags = vault.tagged(vec![RowLabel::Contact(user)]).await?;
        let tag = *tags.first()?;
        let sealed = self
            .inner
            .store
            .load_record(RecordRow::Pin, &tag)
            .await
            .ok()
            .flatten()?;
        let row = SealedRow {
            place: RowPlace::Record(RecordRow::Pin, tag),
            sealed,
        };
        let opened = vault.opened(vec![row]).await?;
        opened
            .into_iter()
            .next()
            .flatten()
            .as_ref()
            .and_then(store_rows::read_pin_row)
    }
}
