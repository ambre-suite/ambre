//! What an application that shows pictures asks of the Sync worker.

use ambre_core::id::{Document, Id};
use ambre_core::{ContentHash, MediaBytes, Payload, Seq, Validated};

use crate::rest::{Request, RestCommand};

/// A request a picture needs from the Sync worker. The application mints the
/// request id, so it matches the answer back. The Logic dispatcher adds the
/// document and lowers it: no application makes a network call or names a
/// key.
#[derive(Debug)]
pub enum MediaRequest {
    /// Store the plaintext of a picture and answer its address.
    Upload {
        id: Seq<Request>,
        data: Payload<MediaBytes>,
    },
    /// Fetch and open the blob an address names.
    Download {
        id: Seq<Request>,
        content_hash: Validated<ContentHash>,
    },
}

impl MediaRequest {
    /// The request id.
    #[must_use]
    pub const fn id(&self) -> Seq<Request> {
        match self {
            Self::Upload { id, .. } | Self::Download { id, .. } => *id,
        }
    }

    /// The command that serves this request for `document_id`.
    #[must_use]
    pub fn lowered(self, document_id: Id<Document>) -> RestCommand {
        match self {
            Self::Upload { data, .. } => RestCommand::UploadMedia { document_id, data },
            Self::Download { content_hash, .. } => RestCommand::DownloadMedia {
                document_id,
                content_hash,
            },
        }
    }
}
