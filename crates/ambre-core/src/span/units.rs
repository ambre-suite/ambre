//! The units of time, and the number each counts its ticks in.

use super::*;

pub(super) mod sealed {
    /// Closes [`super::Tick`], [`super::TimeUnit`] and [`super::TimeBase`]
    /// to the types this module lists.
    pub trait Sealed {}

    impl Sealed for u64 {}
    impl Sealed for i64 {}
    impl Sealed for f64 {}
    impl Sealed for super::Ms {}
    impl Sealed for super::Sec {}
    impl Sealed for super::Ns {}
    impl Sealed for super::FracMs {}
    impl Sealed for super::Day {}
    impl Sealed for super::FracDay {}
    impl Sealed for super::Months {}
    impl Sealed for super::Authored {}
    impl Sealed for super::Relayed {}
    impl Sealed for super::UnixMs {}
    impl Sealed for super::UnixSec {}
    impl Sealed for super::PageLoad {}
    impl Sealed for super::SheetDay {}
    impl Sealed for super::SheetDateTime {}
}

/// The number a unit counts its ticks in: a whole `u64`, a signed `i64` or
/// an `f64`.
///
/// The trait holds what every number shares. A whole `u64` saturates at
/// zero where a method of its own says so; a signed `i64` keeps its sign.
pub trait Tick:
    sealed::Sealed
    + Copy
    + Default
    + PartialEq
    + PartialOrd
    + fmt::Debug
    + fmt::Display
    + Serialize
    + DeserializeOwned
    + 'static
{
    /// The count of zero ticks.
    const ZERO: Self;
}

/// A number a clock unit counts in, so a [`Duration`] converts into it.
pub trait ClockTick: Tick {
    /// The ticks of the unit `U` that `duration` covers. A whole count
    /// rounds down and saturates at `u64::MAX`. The bound keeps a unit to
    /// the number it holds, so `u64` never counts a float unit.
    fn of_duration<U: ClockUnit<Repr = Self>>(duration: Duration) -> Self;
}

impl Tick for u64 {
    const ZERO: Self = 0;
}

impl Tick for i64 {
    const ZERO: Self = 0;
}

impl Tick for f64 {
    const ZERO: Self = 0.0;
}

impl ClockTick for u64 {
    fn of_duration<U: ClockUnit<Repr = Self>>(duration: Duration) -> Self {
        let ticks = duration
            .as_nanos()
            .saturating_mul(u128::from(U::PER_SECOND))
            / u128::from(Ns::PER_SECOND);
        Self::try_from(ticks).unwrap_or(Self::MAX)
    }
}

impl ClockTick for f64 {
    fn of_duration<U: ClockUnit<Repr = Self>>(duration: Duration) -> Self {
        duration.as_secs_f64() * U::PER_SECOND as Self
    }
}

/// The marker of one unit of time.
///
/// The unit fixes the number a span holds, so a unit never holds two kinds
/// of number.
pub trait TimeUnit: sealed::Sealed + 'static {
    /// The number one tick of the unit counts in.
    type Repr: Tick;

    /// The name `Debug` prints, as the hand-written type printed its own.
    const NAME: crate::StaticKey<crate::DebugNames>;
}

/// A unit a clock reads. It divides one second into a whole count of ticks
/// that also divides a billion, so a whole span converts to a [`Duration`]
/// exactly.
pub trait ClockUnit: TimeUnit<Repr: ClockTick> {
    /// The ticks of the unit in one second.
    const PER_SECOND: u64;
}

/// Whole milliseconds.
pub enum Ms {}

/// Whole seconds.
pub enum Sec {}

/// Whole nanoseconds: the unit a benchmark harness reports.
pub enum Ns {}

/// Milliseconds in the `f64` the page clock reads. A span of the unit may
/// be fractional and negative, unlike a whole [`Ms`] of the relay's JSON.
pub enum FracMs {}

impl TimeUnit for Ms {
    type Repr = u64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Millis");
}

impl ClockUnit for Ms {
    const PER_SECOND: u64 = 1_000;
}

impl TimeUnit for Sec {
    type Repr = u64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Seconds");
}

impl ClockUnit for Sec {
    const PER_SECOND: u64 = 1;
}

impl TimeUnit for Ns {
    type Repr = u64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Nanos");
}

impl ClockUnit for Ns {
    const PER_SECOND: u64 = 1_000_000_000;
}

/// Whole days of a spreadsheet calendar. A count of them is signed: the days
/// from a later date back to an earlier one are negative.
///
/// A day is no clock unit, so no [`Duration`] converts into it:
///
/// ```compile_fail,E0599
/// use ambre_core::{Day, TimeSpan};
/// let _ = TimeSpan::<Day>::from_duration(std::time::Duration::from_secs(86_400));
/// ```
///
/// And a spreadsheet date never meets an instant of a clock:
///
/// ```compile_fail,E0308
/// use ambre_core::{Instant, SheetDay, UnixSec};
/// let _ = Instant::<SheetDay>::new(3) - Instant::<UnixSec>::new(3);
/// ```
pub enum Day {}

/// Days of a spreadsheet calendar in an `f64`, the time of day in the
/// fraction.
pub enum FracDay {}

impl TimeUnit for FracMs {
    type Repr = f64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PageMillis");
}

impl ClockUnit for FracMs {
    const PER_SECOND: u64 = 1_000;
}

impl TimeUnit for Day {
    type Repr = i64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("DayCount");
}

impl TimeUnit for FracDay {
    type Repr = f64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("FracDays");
}

/// Whole months of a spreadsheet calendar, as `DATE` and `EDATE` count them
/// from January of some year. A count of them is signed, and it may run past
/// December or below January. A month has no fixed length, so a span of months
/// converts into no other unit.
pub enum Months {}

impl TimeUnit for Months {
    type Repr = i64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("MonthCount");
}
