//! How long the instance keeps a document (`SRV-382`, `SRV-387` to
//! `SRV-389`).
//!
//! The retention applies to Prose, Trame and Toile documents alone. A
//! settings document, a space, a `meta` and a channel hold the account and
//! its conversations, so none of them expires. An expired document takes the
//! delete path an owner takes (`SRV-165`). So no row outlives its objects,
//! and no object outlives its row (`SRV-057`).

use ambre_core::{Instant, Sec, TimeSpan, UnixSec};

use crate::error::AppError;
use crate::state::AppState;

/// One day, the unit an operator sets the retention in.
const ONE_DAY: TimeSpan<Sec> = TimeSpan::<Sec>::new(24 * 3600);

/// The warning window of `ambre-spec-budgets.md` section 8. A retention set
/// or shortened on a running instance waits out this window before it
/// deletes. Each user can then still export a document (`SRV-388`).
pub(crate) const WARNING_WINDOW: TimeSpan<Sec> = ONE_DAY.times(7);

/// How many expired documents one pass deletes. A pass runs once per cycle
/// of the flusher, so a backlog drains over a few cycles.
const PASS_LIMIT: ambre_core::Bounded<crate::db::QueryLimit> =
    ambre_core::Bounded::<crate::db::QueryLimit>::of::<100>();

/// How long the instance keeps a document, read from
/// `DOCUMENT_RETENTION_DAYS`. An install sets none unless the operator asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Retention {
    /// No retention: the relay deletes nothing for its age and reads no
    /// creation time (`SRV-389`).
    #[default]
    Unset,
    /// A document is deleted once its creation is older than this span.
    Keep(TimeSpan<Sec>),
}

/// Why `DOCUMENT_RETENTION_DAYS` does not read as a retention.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RetentionSettingError {
    /// The value is no whole number of days.
    #[error("DOCUMENT_RETENTION_DAYS is not a whole number of days")]
    NotADayCount,
    /// A retention of zero days deletes every document at once; unset the
    /// variable instead.
    #[error("DOCUMENT_RETENTION_DAYS is zero; leave it unset to keep every document")]
    Zero,
}

impl Retention {
    /// The retention a setting names, in whole days. An absent or blank
    /// setting is no retention.
    ///
    /// # Errors
    ///
    /// [`RetentionSettingError`] when the setting names no positive count of
    /// days. The start then fails: a mistyped retention is never silently off.
    pub fn from_setting(setting: Option<&str>) -> Result<Self, RetentionSettingError> {
        let Some(text) = setting.map(str::trim).filter(|t| !t.is_empty()) else {
            return Ok(Self::Unset);
        };
        let days: u64 = text
            .parse()
            .map_err(|_| RetentionSettingError::NotADayCount)?;
        if days == 0 {
            return Err(RetentionSettingError::Zero);
        }
        Ok(Self::Keep(ONE_DAY.times(days)))
    }

    /// The latest creation a document may have to be deleted at `now`, or
    /// `None` with no retention. A retention that took its value at `set_at`
    /// deletes nothing before the warning window has passed since then
    /// (`SRV-388`).
    #[must_use]
    pub fn created_before(
        self,
        now: Instant<UnixSec>,
        set_at: Instant<UnixSec>,
    ) -> Option<Instant<UnixSec>> {
        if now < set_at.plus(WARNING_WINDOW) {
            return None;
        }
        match self {
            Self::Unset => None,
            Self::Keep(span) => Some(Instant::after_epoch(
                now.since(Instant::<UnixSec>::EPOCH.plus(span)),
            )),
        }
    }
}

impl Retention {
    /// The expiry of a document of `kind` created at `created`, on the
    /// relay's clock, under a retention that took its value at `set_at`
    /// (`SRV-379`, `SRV-388`). `None` with no retention, and for a kind that
    /// never expires (`SRV-382`).
    #[must_use]
    pub fn expiry(
        self,
        kind: ambre_core::DocType,
        created: Instant<ambre_core::Relayed>,
        set_at: Instant<UnixSec>,
    ) -> Option<Instant<ambre_core::Relayed>> {
        let Self::Keep(span) = self else {
            return None;
        };
        if !expires(kind) {
            return None;
        }
        let by_age = created.plus(span.to_floor::<ambre_core::Ms>());
        let by_change = Instant::<ambre_core::Relayed>::after_epoch(
            set_at.since_epoch().to_floor::<ambre_core::Ms>(),
        )
        .plus(WARNING_WINDOW.to_floor::<ambre_core::Ms>());
        Some(by_age.max(by_change))
    }

    /// The retention in seconds, as the answer of the limits names it
    /// (`SRV-377`). `None` with no retention.
    #[must_use]
    pub fn span(self) -> Option<TimeSpan<Sec>> {
        match self {
            Self::Unset => None,
            Self::Keep(span) => Some(span),
        }
    }
}

/// Whether a document of `kind` expires under a retention: a Prose, a Trame
/// or a Toile document alone (`SRV-382`).
#[must_use]
pub fn expires(kind: ambre_core::DocType) -> bool {
    matches!(
        kind,
        ambre_core::DocType::Prose | ambre_core::DocType::Trame | ambre_core::DocType::Toile
    )
}

/// Records the retention of this start, and the time it took that value.
/// A start with the value the register holds keeps the earlier time, so a
/// restart grants no new window. No retention clears the record, so a later
/// one grants the window again (`SRV-388`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written. The start then
/// fails, since no pass could date the retention.
pub async fn record(pool: &sqlx::PgPool, retention: Retention) -> Result<(), AppError> {
    match retention {
        Retention::Unset => crate::db::clear_retention(pool).await,
        Retention::Keep(span) => {
            crate::db::record_retention(pool, span, crate::s3::unix_now()).await
        }
    }
}

/// Deletes every Prose, Trame and Toile document whose expiry has passed,
/// through the delete path (`SRV-387`, `SRV-388`). With no retention, it
/// reads nothing (`SRV-389`). A delete that fails keeps its mark, and the
/// pass over unfinished deletes finishes it (`SRV-165`).
pub async fn delete_expired(state: &AppState) {
    if state.config.retention == Retention::Unset {
        return;
    }
    let set_at = match crate::db::retention_set_at(&state.db).await {
        Ok(Some(set_at)) => set_at,
        // A record another start cleared: this pass waits for the next one.
        Ok(None) => return,
        Err(e) => {
            tracing::error!("retention record read failed: {e}");
            return;
        }
    };
    let Some(cutoff) = state
        .config
        .retention
        .created_before(crate::s3::unix_now(), set_at)
    else {
        return;
    };
    let expired = match crate::db::expired_documents(&state.db, cutoff, PASS_LIMIT).await {
        Ok(expired) => expired,
        Err(e) => {
            tracing::error!("expired documents read failed: {e}");
            return;
        }
    };
    for doc in expired {
        if let Err(e) = crate::deletion::delete_document(state, &doc).await {
            tracing::warn!(error = %e, "an expired delete is left to the pass");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days(n: u64) -> TimeSpan<Sec> {
        ONE_DAY.times(n)
    }

    /// `SRV-389`: an absent or blank setting is no retention, which never
    /// names a creation to delete. A mistyped one stops the start.
    #[test]
    fn a_setting_reads_as_whole_days_or_no_retention() {
        assert_eq!(Retention::from_setting(None), Ok(Retention::Unset));
        assert_eq!(Retention::from_setting(Some(" ")), Ok(Retention::Unset));
        assert_eq!(
            Retention::from_setting(Some("30")),
            Ok(Retention::Keep(days(30)))
        );
        assert_eq!(
            Retention::from_setting(Some("30d")),
            Err(RetentionSettingError::NotADayCount)
        );
        assert_eq!(
            Retention::from_setting(Some("0")),
            Err(RetentionSettingError::Zero)
        );
        let now = Instant::<UnixSec>::EPOCH.plus(ONE_DAY.times(1_000));
        assert_eq!(Retention::Unset.created_before(now, Instant::EPOCH), None);
    }

    /// `SRV-388`: inside the warning window after the retention took its
    /// value, no creation is old enough. Past it, the cutoff is the
    /// retention before now.
    #[test]
    fn a_retention_deletes_nothing_inside_the_window_after_its_change() {
        let now = Instant::<UnixSec>::EPOCH.plus(ONE_DAY.times(1_000));
        let keep = Retention::Keep(days(30));
        let recent = Instant::<UnixSec>::EPOCH.plus(ONE_DAY.times(994));
        assert_eq!(keep.created_before(now, recent), None);
        let old = Instant::<UnixSec>::EPOCH.plus(ONE_DAY.times(993));
        assert_eq!(
            keep.created_before(now, old),
            Some(Instant::<UnixSec>::EPOCH.plus(ONE_DAY.times(970)))
        );
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::state::Config;
    use crate::test_helpers::{
        S3Stub, create_test_document, create_test_user, offline_s3, test_app_state, with_s3,
    };
    use ambre_core::id::{Document, Id, Snapshot};
    use std::sync::Arc;

    /// The state of the tests under `retention`, its objects in `stub`.
    async fn state_keeping(
        pool: sqlx::PgPool,
        stub: &S3Stub,
        retention: Retention,
    ) -> Arc<AppState> {
        let base = test_app_state(pool).await;
        let mut state = with_s3(&base, offline_s3(Some(&stub.endpoint)));
        let config = Config {
            retention,
            ..(*state.config).clone()
        };
        Arc::get_mut(&mut state).expect("one owner").config = Arc::new(config);
        state
    }

    /// A document of `kind`, created `age_days` ago, with one object.
    async fn aged(state: &AppState, stub: &S3Stub, kind: &str, age_days: i32) -> Id<Document> {
        let owner = create_test_user(&state.db, &format!("{kind}{age_days}@ambre.app")).await;
        let doc = create_test_document(&state.db, owner, kind).await;
        sqlx::query(
            "UPDATE documents SET created_at = now() - make_interval(days => $2) WHERE id = $1",
        )
        .bind(crate::db::id_to_uuid(doc))
        .bind(age_days)
        .execute(&state.db)
        .await
        .unwrap();
        let key = crate::s3::format_s3_snapshot_key(
            &state.config.s3_env_prefix,
            &doc,
            &Id::<Snapshot>::mint(),
        );
        stub.put(key.as_str().to_owned());
        doc
    }

    async fn held(state: &AppState, doc: &Id<Document>) -> bool {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM documents WHERE id = $1")
            .bind(crate::db::id_to_uuid(*doc))
            .fetch_one(&state.db)
            .await
            .unwrap();
        n == 1
    }

    fn objects_of(stub: &S3Stub, doc: &Id<Document>) -> usize {
        stub.keys()
            .iter()
            .filter(|k| k.contains(&doc.to_string()))
            .count()
    }

    /// Backdates the record of the retention past the warning window.
    async fn window_passed(state: &AppState) {
        sqlx::query("UPDATE instance_retention SET set_at = set_at - $1")
            .bind(i64::try_from(ONE_DAY.times(8).get()).unwrap())
            .execute(&state.db)
            .await
            .unwrap();
    }

    /// `SRV-387`: a Prose document created before the retention goes, its
    /// objects with it, through the delete path. A younger one stays.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn an_expired_document_goes_with_its_objects(pool: sqlx::PgPool) {
        let stub = S3Stub::spawn([]).await;
        let keep = Retention::Keep(ONE_DAY.times(30));
        let state = state_keeping(pool, &stub, keep).await;
        record(&state.db, keep).await.unwrap();
        window_passed(&state).await;
        let old = aged(&state, &stub, "prose", 40).await;
        let young = aged(&state, &stub, "trame", 10).await;

        delete_expired(&state).await;

        assert!(!held(&state, &old).await);
        assert_eq!(objects_of(&stub, &old), 0);
        assert!(held(&state, &young).await);
        assert_eq!(objects_of(&stub, &young), 1);
    }

    /// `SRV-382`: a Murmure document and a settings document older than the
    /// retention stay, while a Toile document of the same age goes.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn only_prose_trame_and_toile_documents_expire(pool: sqlx::PgPool) {
        let stub = S3Stub::spawn([]).await;
        let keep = Retention::Keep(ONE_DAY.times(30));
        let state = state_keeping(pool, &stub, keep).await;
        record(&state.db, keep).await.unwrap();
        window_passed(&state).await;
        let channel = aged(&state, &stub, "murmure", 400).await;
        let settings = aged(&state, &stub, "settings", 401).await;
        let board = aged(&state, &stub, "toile", 402).await;

        delete_expired(&state).await;

        assert!(held(&state, &channel).await);
        assert!(held(&state, &settings).await);
        assert!(!held(&state, &board).await);
    }

    /// `SRV-388`: a retention set on a running instance deletes nothing
    /// before the warning window has passed since it took its value. A start
    /// with the same value keeps that time, and a new value moves it.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_retention_set_on_a_running_instance_waits_out_the_warning_window(
        pool: sqlx::PgPool,
    ) {
        let stub = S3Stub::spawn([]).await;
        let keep = Retention::Keep(ONE_DAY.times(30));
        let state = state_keeping(pool, &stub, keep).await;
        record(&state.db, keep).await.unwrap();
        let old = aged(&state, &stub, "prose", 400).await;

        delete_expired(&state).await;
        assert!(held(&state, &old).await, "the window holds the delete");

        window_passed(&state).await;
        let dated = crate::db::retention_set_at(&state.db).await.unwrap();
        record(&state.db, keep).await.unwrap();
        assert_eq!(crate::db::retention_set_at(&state.db).await.unwrap(), dated);
        let shorter = Retention::Keep(ONE_DAY.times(20));
        record(&state.db, shorter).await.unwrap();
        assert_ne!(crate::db::retention_set_at(&state.db).await.unwrap(), dated);

        record(&state.db, keep).await.unwrap();
        window_passed(&state).await;
        delete_expired(&state).await;
        assert!(!held(&state, &old).await, "past the window it goes");
    }

    /// `SRV-389`: with no retention, the record is cleared and a document of
    /// any age stays.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn an_unset_retention_deletes_nothing(pool: sqlx::PgPool) {
        let stub = S3Stub::spawn([]).await;
        let state = state_keeping(pool, &stub, Retention::Unset).await;
        let keep = Retention::Keep(ONE_DAY.times(30));
        record(&state.db, keep).await.unwrap();
        window_passed(&state).await;
        record(&state.db, Retention::Unset).await.unwrap();
        assert_eq!(crate::db::retention_set_at(&state.db).await.unwrap(), None);
        let old = aged(&state, &stub, "prose", 4000).await;

        delete_expired(&state).await;

        assert!(held(&state, &old).await);
        assert_eq!(objects_of(&stub, &old), 1);
    }
}
