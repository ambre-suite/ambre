//! Where the membership log of one document stood when this client last read
//! it, and the row the local store keeps it in.

use super::*;

/// Where the membership log of one document stood when this client last
/// accepted it (`SYNC-290`, `SYNC-291`). The anchor and the head are the
/// footing of the checks of an open. The key is the document key that open
/// or the rotation after it accepted, and the links are the chain it held
/// (`SYNC-308`). The writers are the keys the walk granted a writing role,
/// which a listed name is checked against after a reload (`SYNC-335`). The
/// Sync worker builds it, the local store keeps it, and nothing else reads
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptLog {
    /// The digest of the first entry the walk started from.
    pub anchor: ambre_core::FixedBytes<ambre_core::EntryDigest>,
    /// The latest valid head this client walked or signed.
    pub head: ambre_protocol::LogHead,
    /// The id of the document key the checks accepted last.
    pub key: ambre_core::FixedBytes<ambre_core::KeyId>,
    /// The links the open or the rotation held, each signed by a writer of
    /// the log. A reload rebuilds the chain from them, and refuses a chain
    /// the log no longer extends (`SYNC-308`).
    pub links: Vec<ambre_protocol::KeyLink>,
    /// The signing keys the walk granted a writing role, in ascending
    /// order. A listed name opens only under one of them (`SYNC-135`,
    /// `SYNC-335`).
    pub writers: Vec<ambre_core::FixedBytes<ambre_core::PublicKey>>,
}

/// The role of a [`KeptLog`] as the local store holds it: its postcard
/// encoding. `Payload<KeptLogRow>`.
pub enum KeptLogRow {}

impl ambre_core::PayloadKind for KeptLogRow {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("KeptLogRow");
}

impl KeptLog {
    /// The row the local store keeps.
    ///
    /// # Errors
    ///
    /// The encoder's error, which a value of fixed fields never reaches.
    pub fn to_row(&self) -> Result<ambre_core::Payload<KeptLogRow>, postcard::Error> {
        postcard::to_allocvec(self).map(ambre_core::Payload::new)
    }

    /// The kept log a row holds. It is `None` for bytes that are not one: a
    /// row an older or a later build wrote, or a damaged one. A row with
    /// bytes past the kept log is no row either. The store then holds no
    /// head and no chain for that log. The next open walks from its served
    /// anchor and fetches the links again (`SYNC-308`).
    #[must_use]
    pub fn from_row(row: &ambre_core::Payload<KeptLogRow>) -> Option<Self> {
        match postcard::take_from_bytes(row.as_bytes()) {
            Ok((kept, [])) => Some(kept),
            _ => None,
        }
    }
}
