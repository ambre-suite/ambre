//! What a handler owes the other threads (`BUS-010`). The dispatcher fans out
//! each effect: an envelope to the view, a write to the local store.
use crate::message::Murmure;
use ambre_bus::SyncCommand;
use ambre_core::id::{Channel, Document, Id};

/// The Logic to UI envelope, over the document sum `D` of the Logic runtime.
/// The runtime builds the variants of its channel plane alone.
pub type UiEvent<D> = ambre_bus::UiEvent<D, Murmure>;

/// One write of a channel document to the local store, which the Main thread
/// performs (`RESID-004`, `RESID-010`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreWrite {
    /// The whole document, written as the channel's view closes.
    Snapshot(ambre_core::Payload<ambre_core::SnapshotBytes>),
    /// Not a write: the channel's view closed, so the copy may leave the
    /// store once the relay holds every change (`RESID-008`).
    Hidden,
    /// Not a write: the channel reopens, so the store reads the copy back.
    ReadBack,
    /// Not a write: the copy leaves the store whole. A channel whose log
    /// roots outside its space left it, so no later open finds it
    /// (`SYNC-233`).
    Erase,
}

/// One message the runtime owes another thread, in the order it owes it.
#[derive(Debug)]
pub enum Effect<D> {
    /// An event for the view.
    Ui(UiEvent<D>),
    /// A command for the Sync worker.
    Sync(SyncCommand),
    /// A write for the local store.
    Store(Id<Document>, StoreWrite),
    /// The image `media_ref`, stored under `document_id`, fetched and decoded
    /// for the preview the view of `channel_id` paints. The Logic runtime
    /// holds the decoders (`ambre-spec-murmure-attachments.md`).
    Preview {
        channel_id: Id<Channel>,
        document_id: Id<Document>,
        media_ref: ambre_core::Validated<ambre_bus::ContentHash>,
    },
}
