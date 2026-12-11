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

/// The unit tests of this module.
#[cfg(test)]
#[path = "retention_tests.rs"]
mod tests;

/// The tests of this module against a database.
#[cfg(test)]
#[path = "retention_db_tests.rs"]
mod db_tests;
