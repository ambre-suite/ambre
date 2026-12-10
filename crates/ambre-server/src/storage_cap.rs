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

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(n: u64) -> Count<Octets> {
        Count::<Octets>::new(n)
    }

    /// `SRV-385`: an absent or blank setting is no cap, and no cap admits a
    /// write of any size beside any count.
    #[test]
    fn an_unset_cap_admits_every_write() {
        assert_eq!(StorageCap::from_setting(None), Ok(StorageCap::Unset));
        assert_eq!(StorageCap::from_setting(Some("  ")), Ok(StorageCap::Unset));
        assert_eq!(
            StorageCap::Unset.admits(bytes(u64::MAX), bytes(u64::MAX)),
            CapFit::Room
        );
    }

    /// `SRV-384`: a cap admits a write that reaches it, and refuses one byte
    /// past it.
    #[test]
    fn a_cap_refuses_the_write_that_passes_it() {
        let cap = StorageCap::from_setting(Some("1000")).unwrap();
        assert_eq!(cap, StorageCap::Bytes(bytes(1000)));
        assert_eq!(cap.admits(bytes(900), bytes(100)), CapFit::Room);
        assert_eq!(cap.admits(bytes(900), bytes(101)), CapFit::Full);
        assert_eq!(cap.admits(bytes(u64::MAX), bytes(1)), CapFit::Full);
    }

    /// A mistyped cap stops the start rather than turning the cap off.
    #[test]
    fn a_setting_that_is_no_positive_count_is_refused() {
        assert_eq!(
            StorageCap::from_setting(Some("200MB")),
            Err(CapSettingError::NotACount)
        );
        assert_eq!(
            StorageCap::from_setting(Some("-1")),
            Err(CapSettingError::NotACount)
        );
        assert_eq!(
            StorageCap::from_setting(Some("0")),
            Err(CapSettingError::Zero)
        );
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::state::Config;
    use crate::test_helpers::{create_test_document, create_test_user, test_app_state};
    use std::sync::Arc;

    fn bytes(n: u64) -> Count<Octets> {
        Count::<Octets>::new(n)
    }

    /// The state of the tests, under `cap`.
    async fn state_capped(pool: sqlx::PgPool, cap: StorageCap) -> Arc<AppState> {
        let mut state = test_app_state(pool).await;
        let config = Config {
            storage_cap: cap,
            ..(*state.config).clone()
        };
        Arc::get_mut(&mut state).expect("one owner").config = Arc::new(config);
        state
    }

    /// Fills the owner of `document` with `n` bytes of one delta.
    async fn fill(state: &AppState, document: &Id<Document>, n: u64) {
        db::insert_update(
            &state.db,
            &db::NewUpdate {
                document_id: document,
                author_pubkey: &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array(
                    [6u8; 32],
                ),
                snapshot_id: &Id::<ambre_core::id::Snapshot>::mint(),
                clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(
                    1,
                ),
                seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
            },
            &ambre_core::ObjectKey::new("updates/fill".to_owned()),
            bytes(n),
        )
        .await
        .unwrap();
    }

    /// `SRV-385`: with no cap, a write of any size passes, and the register
    /// is never read: a closed pool would fail the read.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn an_unset_cap_reads_nothing_and_refuses_nothing(pool: sqlx::PgPool) {
        let state = state_capped(pool.clone(), StorageCap::Unset).await;
        pool.close().await;
        let document = Id::<Document>::mint();
        assert!(
            admit_write(&state, &document, bytes(u64::MAX))
                .await
                .is_ok()
        );
        let mut counts = StoredCounts::default();
        assert!(
            counts
                .admit(&state, document, bytes(u64::MAX))
                .await
                .is_ok()
        );
    }

    /// `SRV-384`: a write to a document is refused when it takes the owner
    /// past the cap. A socket adds the deltas it admits to the count it holds,
    /// so a burst inside one read is refused once it passes the cap.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_write_past_the_cap_of_the_owner_is_refused(pool: sqlx::PgPool) {
        let state = state_capped(pool.clone(), StorageCap::Bytes(bytes(1000))).await;
        let owner = create_test_user(&pool, "owner@ambre.app").await;
        let document = create_test_document(&pool, owner, "prose").await;
        fill(&state, &document, 900).await;

        assert!(admit_write(&state, &document, bytes(100)).await.is_ok());
        assert!(matches!(
            admit_write(&state, &document, bytes(101)).await,
            Err(AppError::StorageFull)
        ));

        let mut counts = StoredCounts::default();
        assert!(counts.admit(&state, document, bytes(60)).await.is_ok());
        assert!(matches!(
            counts.admit(&state, document, bytes(60)).await,
            Err(AppError::StorageFull)
        ));
        assert!(counts.admit(&state, document, bytes(40)).await.is_ok());
    }

    /// `SRV-386`: a cap lowered below the bytes an account holds deletes
    /// nothing. Each write that adds to the account is refused, and the
    /// count it holds is the same after the refusal.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_cap_lowered_below_an_account_refuses_and_deletes_nothing(pool: sqlx::PgPool) {
        let state = state_capped(pool.clone(), StorageCap::Bytes(bytes(1000))).await;
        let owner = create_test_user(&pool, "owner@ambre.app").await;
        let document = create_test_document(&pool, owner, "prose").await;
        fill(&state, &document, 2000).await;

        assert!(matches!(
            admit_write(&state, &document, bytes(1)).await,
            Err(AppError::StorageFull)
        ));
        let mut counts = StoredCounts::default();
        assert!(matches!(
            counts.admit(&state, document, bytes(1)).await,
            Err(AppError::StorageFull)
        ));
        assert_eq!(
            db::stored_bytes_of_owner(&state.db, &document)
                .await
                .unwrap(),
            bytes(2000)
        );
    }

    /// `SRV-390`, `SRV-391`: two blobs carry no size: a snapshot recorded
    /// with no cap, and a delta object from before the sizes. Both count
    /// zero, so a write up to the cap passes. The measure of a start under the cap then reads each object,
    /// and the count holds every byte.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_start_under_a_cap_measures_each_blob_no_write_sized(pool: sqlx::PgPool) {
        let stub = crate::test_helpers::S3Stub::spawn([]).await;
        let base = state_capped(pool.clone(), StorageCap::Bytes(bytes(1000))).await;
        let state = crate::test_helpers::with_s3(
            &base,
            crate::test_helpers::offline_s3(Some(&stub.endpoint)),
        );
        let owner = create_test_user(&pool, "owner@ambre.app").await;
        let document = create_test_document(&pool, owner, "prose").await;
        let snapshot = ambre_core::ObjectKey::new("snapshots/old".to_owned());
        db::create_snapshot(
            &pool,
            &document,
            Id::<ambre_core::id::Snapshot>::mint(),
            &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([6u8; 32]),
            &snapshot,
            ambre_core::Seq::<ambre_core::Relay>::new(0),
            None,
        )
        .await
        .unwrap();
        stub.put_sized(snapshot.as_str().to_owned(), 300);
        fill(&state, &document, 50).await;
        sqlx::query("UPDATE updates SET size_bytes = NULL")
            .execute(&pool)
            .await
            .unwrap();
        stub.put_sized("updates/fill".to_owned(), 50);

        assert_eq!(
            db::stored_bytes_of_owner(&pool, &document).await.unwrap(),
            bytes(0)
        );
        assert!(admit_write(&state, &document, bytes(1000)).await.is_ok());

        measure_unsized(Arc::clone(&state)).await;

        assert_eq!(
            db::stored_bytes_of_owner(&pool, &document).await.unwrap(),
            bytes(350)
        );
        assert!(matches!(
            admit_write(&state, &document, bytes(651)).await,
            Err(AppError::StorageFull)
        ));
    }
}
