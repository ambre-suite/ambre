//! The rules of the session's time zone, which the Word mapping reads and
//! writes a date's wall time under (`PROSE-IO-084`, `PROSE-IO-085`).
//!
//! It links the IANA database, bundled, so it lives behind the `word`
//! feature: the Office module carries it and the Main instance never does.

use ambre_core::{Authored, Instant};

use crate::TimeZone;

/// A zone the database knows, its rules loaded.
#[derive(Clone, Debug)]
pub struct Zone(jiff::tz::TimeZone);

/// A zone name the database does not hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the time zone of the session is not one the converter knows")]
pub struct UnknownZone;

impl Zone {
    /// The rules of `zone`.
    ///
    /// # Errors
    ///
    /// [`UnknownZone`] for a name the bundled database does not hold.
    pub fn resolve(zone: &TimeZone) -> Result<Self, UnknownZone> {
        jiff::tz::TimeZone::get(zone.name())
            .map(Self)
            .map_err(|_| UnknownZone)
    }

    /// UTC, whose wall time is the instant.
    #[must_use]
    pub fn utc() -> Self {
        Self(jiff::tz::TimeZone::UTC)
    }

    /// The instant the wall time `wall` names in this zone, `wall` held as
    /// if it were UTC. A wall time a clock skips or repeats at a change of
    /// offset reads as the offset before the change. `None` past the range
    /// a date holds.
    #[must_use]
    pub fn instant_of(&self, wall: Instant<Authored>) -> Option<Instant<Authored>> {
        let civil = jiff::tz::TimeZone::UTC.to_datetime(timestamp(wall)?);
        let instant = self.0.to_ambiguous_timestamp(civil).compatible().ok()?;
        instant_at(instant)
    }

    /// The wall time of `instant` in this zone, held as if it were UTC.
    /// `None` past the range a date holds.
    #[must_use]
    pub fn wall_of(&self, instant: Instant<Authored>) -> Option<Instant<Authored>> {
        let civil = self.0.to_datetime(timestamp(instant)?);
        instant_at(civil.to_zoned(jiff::tz::TimeZone::UTC).ok()?.timestamp())
    }
}

fn timestamp(at: Instant<Authored>) -> Option<jiff::Timestamp> {
    jiff::Timestamp::from_millisecond(i64::try_from(at.get()).ok()?).ok()
}

fn instant_at(at: jiff::Timestamp) -> Option<Instant<Authored>> {
    u64::try_from(at.as_millisecond()).ok().map(Instant::new)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "zone_tests.rs"]
mod tests;
