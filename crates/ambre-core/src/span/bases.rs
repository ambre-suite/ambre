//! The time bases: the clock an instant was read on, and the epoch it counts
//! from.

use super::*;

/// The marker of one time base: the clock an instant was read on, and the
/// epoch it counts from.
///
/// Two bases of one unit stay apart. A peer's clock is untrusted, and the
/// relay's is not, so an instant of one never compares to the other.
pub trait TimeBase: sealed::Sealed + 'static {
    /// The unit an instant of the base counts in.
    type Unit: TimeUnit;

    /// The name `Debug` prints, as the hand-written type printed its own.
    const NAME: crate::StaticKey<crate::DebugNames>;
}

/// A wall clock in Unix milliseconds, as an author's clock reads it. A
/// document stores its instant: the time of a message, a comment or a reply.
///
/// Display only: a peer's clock is untrusted, so no rule orders or refuses a
/// write on it (`ambre-spec-murmure-schema.md section 2`). A view stamps it,
/// because the Logic thread reads no clock.
pub enum Authored {}

/// A wall clock in Unix milliseconds, as the relay's clock reads it when the
/// relay writes a row: the update time of a listed document.
///
/// A client reads it and stamps nothing on it. Apart from [`Authored`], which
/// an untrusted author's clock writes, so one never stands for the other:
///
/// ```compile_fail,E0308
/// use ambre_core::{Authored, Instant, Relayed};
/// let _: Instant<Relayed> = Instant::<Authored>::new(3);
/// ```
///
/// Apart from [`UnixMs`] too, the reader's own clock. The two meet at
/// [`Instant::age_at`] alone, for display, and never through `since`:
///
/// ```compile_fail,E0308
/// use ambre_core::{Instant, Relayed, UnixMs};
/// let _ = Instant::<Relayed>::new(3).since(Instant::<UnixMs>::new(1));
/// ```
pub enum Relayed {}

/// Whole milliseconds since the Unix epoch, read off the reader's own
/// clock. The sliding window of the relay's rate limiter reads it, and so
/// does the deadline of a client's reconnect. Apart from [`Authored`],
/// which an untrusted author's clock writes.
pub enum UnixMs {}

/// Whole seconds since the Unix epoch: the clock of a token's `iat` and
/// `exp`, and of a delete's second sweep.
pub enum UnixSec {}

/// The page's monotonic clock, in milliseconds since the page loaded, as
/// `performance.now()` and a frame callback read it.
///
/// Never a wall clock: it starts again on every load, so no document stores
/// an instant of it.
pub enum PageLoad {}

/// Whole days from the spreadsheet epoch, 1899-12-30, as a formula reads a
/// date. Every count of days is a date, before the epoch too.
pub enum SheetDay {}

/// Days from the spreadsheet epoch with the time of day in the fraction, as
/// a cell's number reads as a date and a time.
pub enum SheetDateTime {}

impl TimeBase for Authored {
    type Unit = Ms;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Timestamp");
}

impl TimeBase for Relayed {
    type Unit = Ms;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("RelayMillis");
}

impl TimeBase for UnixMs {
    type Unit = Ms;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("UnixMillis");
}

impl TimeBase for UnixSec {
    type Unit = Sec;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("UnixSeconds");
}

impl TimeBase for PageLoad {
    type Unit = FracMs;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PageTime");
}

impl TimeBase for SheetDay {
    type Unit = Day;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("DaySerial");
}

impl TimeBase for SheetDateTime {
    type Unit = FracDay;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("DateSerial");
}
