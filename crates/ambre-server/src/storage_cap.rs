//! The storage cap of an instance: the bytes each account may store
//! (`SRV-383` to `SRV-385`).
//!
//! The cap counts every blob of every document an account owns. A write to a
//! document adds to its owner, whoever writes, so an editor can be refused on
//! the space of another account. The relay counts lengths it already holds,
//! and learns nothing new (`ZK-061`).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use ambre_core::id::{Document, Id};
use ambre_core::{Count, Octets};

use crate::db;
use crate::error::AppError;
use crate::state::AppState;

/// How long a socket trusts the stored bytes it read for a document, the row
/// of `ambre-spec-budgets.md` section 8. It matches the membership recheck,
/// so a socket reads the register at the same pace for both.
pub(crate) const STORED_BYTES_TTL: Duration = Duration::from_secs(30);

/// The cap an operator sets on the bytes of each account, read from
/// `STORAGE_CAP_BYTES`. An install sets none unless the operator asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StorageCap {
    /// No cap: the relay refuses nothing for its size and reads no count
    /// (`SRV-385`).
    #[default]
    Unset,
    /// Each account stores at most this many bytes.
    Bytes(Count<Octets>),
}

/// Why `STORAGE_CAP_BYTES` does not read as a cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CapSettingError {
    /// The value is no whole number of bytes.
    #[error("STORAGE_CAP_BYTES is not a whole number of bytes")]
    NotACount,
    /// A cap of zero bytes refuses every write; unset the variable instead.
    #[error("STORAGE_CAP_BYTES is zero; leave it unset for no cap")]
    Zero,
}

/// Whether a write fits under the cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapFit {
    /// The owner stays at or under the cap with the write.
    Room,
    /// The write takes the owner past the cap.
    Full,
}

impl StorageCap {
    /// The cap a setting names. An absent or blank setting is no cap.
    ///
    /// # Errors
    ///
    /// [`CapSettingError`] when the setting names no positive count of bytes.
    /// The start then fails: a cap the operator mistyped is never silently
    /// off.
    pub fn from_setting(setting: Option<&str>) -> Result<Self, CapSettingError> {
        let Some(text) = setting.map(str::trim).filter(|t| !t.is_empty()) else {
            return Ok(Self::Unset);
        };
        let bytes: u64 = text.parse().map_err(|_| CapSettingError::NotACount)?;
        if bytes == 0 {
            return Err(CapSettingError::Zero);
        }
        Ok(Self::Bytes(Count::<Octets>::new(bytes)))
    }

    /// Whether `incoming` bytes fit beside the `stored` bytes of the owner.
    /// No cap admits every write (`SRV-385`).
    #[must_use]
    pub fn admits(self, stored: Count<Octets>, incoming: Count<Octets>) -> CapFit {
        match self {
            Self::Unset => CapFit::Room,
            Self::Bytes(cap) if stored.plus(incoming) > cap => CapFit::Full,
            Self::Bytes(_) => CapFit::Room,
        }
    }
}

/// Refuses a write of `incoming` bytes to `document` that takes its owner past
/// the cap (`SRV-384`). With no cap, it reads nothing and admits the write
/// (`SRV-385`).
///
/// # Errors
///
/// [`AppError::StorageFull`] past the cap, and [`AppError::Database`] when
/// the register cannot be read.
pub(crate) async fn admit_write(
    state: &AppState,
    document: &Id<Document>,
    incoming: Count<Octets>,
) -> Result<(), AppError> {
    let cap = state.config.storage_cap;
    if cap == StorageCap::Unset {
        return Ok(());
    }
    let stored = db::stored_bytes_of_owner(&state.db, document).await?;
    match cap.admits(stored, incoming) {
        CapFit::Room => Ok(()),
        CapFit::Full => Err(AppError::StorageFull),
    }
}

/// How many blobs one round of the measure heads.
const MEASURE_ROUND: ambre_core::Bounded<crate::db::QueryLimit> =
    ambre_core::Bounded::<crate::db::QueryLimit>::of::<100>();

/// Measures every blob whose size no write recorded, from the head of its
/// object, at a start under a cap (`SRV-390`). Until it ends, the count reads
/// such a blob as zero bytes, in a refusal and in the answer of the limits
/// alike (`SRV-391`). A blob whose object is gone counts zero. A round that
/// fails stops the measure; the next start runs it again.
pub(crate) async fn measure_unsized(state: std::sync::Arc<AppState>) {
    if state.config.storage_cap == StorageCap::Unset {
        return;
    }
    loop {
        let blobs = match db::unsized_blobs(&state.db, MEASURE_ROUND).await {
            Ok(blobs) if blobs.is_empty() => return,
            Ok(blobs) => blobs,
            Err(e) => {
                tracing::error!("storage measure: a store read failed: {e}");
                return;
            }
        };
        for blob in &blobs {
            let key = match blob {
                db::Unsized::Snapshot(_, key)
                | db::Unsized::Batch(key)
                | db::Unsized::Delta(_, _, key) => key,
            };
            let size = match crate::s3::object_size(&state.s3, &state.s3_bucket, key).await {
                Ok(size) => size.unwrap_or_default(),
                Err(e) => {
                    tracing::error!("storage measure: a head failed: {e}");
                    return;
                }
            };
            if let Err(e) = db::record_size(&state.db, blob, size).await {
                tracing::error!("storage measure: a size write failed: {e}");
                return;
            }
        }
    }
}

/// The stored bytes one socket read for the owner of each document it writes,
/// and when. The deltas it admits add to the count, so a burst inside
/// [`STORED_BYTES_TTL`] counts its own bytes.
#[derive(Debug, Default)]
pub(crate) struct StoredCounts(HashMap<Id<Document>, Counted>);

/// One read of the stored bytes of the owner of a document.
#[derive(Debug, Clone, Copy)]
struct Counted {
    stored: Count<Octets>,
    read_at: Instant,
}

impl StoredCounts {
    /// Refuses a delta of `incoming` bytes to `document` that takes its owner
    /// past the cap (`SRV-384`). The register is read again once the count is
    /// older than [`STORED_BYTES_TTL`]. With no cap, it reads nothing.
    ///
    /// # Errors
    ///
    /// [`AppError::StorageFull`] past the cap, and [`AppError::Database`]
    /// when the register cannot be read.
    pub(crate) async fn admit(
        &mut self,
        state: &AppState,
        document: Id<Document>,
        incoming: Count<Octets>,
    ) -> Result<(), AppError> {
        let cap = state.config.storage_cap;
        if cap == StorageCap::Unset {
            return Ok(());
        }
        let fresh = self
            .0
            .get(&document)
            .filter(|c| c.read_at.elapsed() < STORED_BYTES_TTL)
            .copied();
        let counted = match fresh {
            Some(c) => c,
            None => Counted {
                stored: db::stored_bytes_of_owner(&state.db, &document).await?,
                read_at: Instant::now(),
            },
        };
        match cap.admits(counted.stored, incoming) {
            CapFit::Full => {
                self.0.insert(document, counted);
                Err(AppError::StorageFull)
            }
            CapFit::Room => {
                self.0.insert(
                    document,
                    Counted {
                        stored: counted.stored.plus(incoming),
                        read_at: counted.read_at,
                    },
                );
                Ok(())
            }
        }
    }

    /// The socket left `document`: its count goes with it.
    pub(crate) fn forget(&mut self, document: &Id<Document>) {
        self.0.remove(document);
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "storage_cap_tests.rs"]
mod tests;

/// The tests of this module against a database.
#[cfg(test)]
#[path = "storage_cap_db_tests.rs"]
mod db_tests;
