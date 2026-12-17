//! The pin of a contact's keys, a sealed record of the local store
//! (`RESID-038`). An invite leaves only once its pin is durable
//! (`CHROME-052`).

use ambre_bus::{RecipientKeys, RecordRow, RowLabel, RowPlace, SealedRow};
use ambre_core::id::{Id, User};
use ambre_logic::persistence::{Commit, Keep};
use ambre_logic::store_rows;

use super::LocalStore;

impl LocalStore {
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
