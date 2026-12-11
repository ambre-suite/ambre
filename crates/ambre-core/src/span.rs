//! Spans and instants of time, one marker type per unit and per time base.
//!
//! The relay counts a lease in milliseconds and a token's life in seconds.
//! A bare integer lets one reach a place that expects the other, a factor
//! of a thousand off. A [`TimeSpan`] carries its unit as a type parameter,
//! and an [`Instant`] carries its time base, so the compiler refuses the
//! slip. An instant is kept apart from a span. Each reads and writes the
//! bare number of its unit, as `#[serde(transparent)]` writes it.
//!
//! | Unit | Number | Example |
//! | :--- | :--- | :--- |
//! | [`Ms`] | `u64` | a lease, a retry delay |
//! | [`Sec`] | `u64` | a token's life, a retention window |
//! | [`Ns`] | `u64` | a benchmark mean |
//! | [`FracMs`] | `f64` | a frame's cost, a blink period |
//! | [`Day`] | `i64` | the days between two spreadsheet dates |
//! | [`FracDay`] | `f64` | a spreadsheet date with its time of day |
//!
//! | Time base | Unit | Example |
//! | :--- | :--- | :--- |
//! | [`Authored`] | [`Ms`] | the time of a message, which an author's clock writes |
//! | [`Relayed`] | [`Ms`] | the update time of a listed document, which the relay stamps |
//! | [`UnixMs`] | [`Ms`] | the window of the relay's rate limiter |
//! | [`UnixSec`] | [`Sec`] | a token's `exp`, a delete's second sweep |
//! | [`PageLoad`] | [`FracMs`] | a frame callback, read on the page's monotonic clock |
//! | [`SheetDay`] | [`Day`] | a whole spreadsheet date, its days from 1899-12-30 |
//! | [`SheetDateTime`] | [`FracDay`] | a spreadsheet date with its time of day in the fraction |
//!
//! Both traits are sealed: each marker is an enum with no variant, and the
//! list in this module is the whole set. The two spreadsheet bases live here
//! for that reason: the seal keeps every unit in this module, though only
//! the Trame calendar reads them.
//!
//! A unit a clock reads divides one second, so it converts to and from a
//! [`Duration`]: it implements [`ClockUnit`]. A day is no such unit. A
//! spreadsheet counts its days apart from any clock, so [`Day`] and
//! [`FracDay`] stay off that trait and never meet a [`Duration`].

use crate::Count;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An instant on a time base: [`Instant`].
mod instant;
/// The signed 64-bit stored form of a count: [`StoredAsI64`].
mod stored;

pub use instant::Instant;
pub use stored::{LamportStamp, StoredAsI64, stored_as_i64};

/// How many times in a row one request has failed: the count a retry
/// backs off by.
pub enum Failures {}

impl crate::NarrowCount for Failures {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("FailureCount");
}

mod sealed {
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

impl TimeSpan<Months> {
    /// The two spans together, held at either end of `i64`.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self::new(self.ticks.saturating_add(other.ticks))
    }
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

/// A span of time, counted in the unit `U` names.
///
/// The unit fixes the number the span holds (`TimeUnit::Repr`). A span of
/// one unit meets a span of another only through [`TimeSpan::to_floor`] or
/// a named method. `new` wraps the number, and `get` unwraps it for a
/// foreign API. No rule bounds a span, so the type has no fallible
/// constructor.
pub struct TimeSpan<U: TimeUnit> {
    ticks: U::Repr,
    unit: PhantomData<fn() -> U>,
}

impl<U: TimeUnit> TimeSpan<U> {
    /// The span of zero ticks.
    pub const ZERO: Self = Self::new(<U::Repr as Tick>::ZERO);

    /// The span of `ticks` units. The constructor checks nothing.
    #[must_use]
    pub const fn new(ticks: U::Repr) -> Self {
        Self {
            ticks,
            unit: PhantomData,
        }
    }

    /// The number of units, for a foreign API that takes the number.
    #[must_use]
    pub const fn get(self) -> U::Repr {
        self.ticks
    }
}

impl<U: ClockUnit> TimeSpan<U> {
    /// The span `duration` covers. A whole unit rounds down and saturates
    /// at `u64::MAX`; a float unit keeps the fraction.
    #[must_use]
    pub fn from_duration(duration: Duration) -> Self {
        Self::new(<U::Repr as ClockTick>::of_duration::<U>(duration))
    }
}

impl<U: ClockUnit<Repr = u64>> TimeSpan<U> {
    /// The span in the unit `V`, rounded down to a whole tick of `V` and
    /// saturating at `u64::MAX` ticks.
    #[must_use]
    pub const fn to_floor<V: ClockUnit<Repr = u64>>(self) -> TimeSpan<V> {
        let wide = (self.ticks as u128) * (V::PER_SECOND as u128) / (U::PER_SECOND as u128);
        TimeSpan::new(if wide > u64::MAX as u128 {
            u64::MAX
        } else {
            wide as u64
        })
    }

    /// The span, as the standard library counts it. The unit divides a
    /// billion, so the conversion is exact.
    #[must_use]
    pub const fn to_duration(self) -> Duration {
        let secs = self.ticks / U::PER_SECOND;
        let rest = self.ticks % U::PER_SECOND;
        // `rest` is below `PER_SECOND`, so the nanoseconds stay below a
        // billion and fit the `u32` of `Duration::new`.
        let nanos = rest * (1_000_000_000 / U::PER_SECOND);
        Duration::new(secs, nanos as u32)
    }

    /// The span shortened by `other`, or `None` when `other` is longer: a
    /// span is never negative.
    #[must_use]
    pub const fn checked_sub(self, other: Self) -> Option<Self> {
        match self.ticks.checked_sub(other.ticks) {
            Some(ticks) => Some(Self::new(ticks)),
            None => None,
        }
    }

    /// The span `n` times over, saturating at `u64::MAX` ticks.
    #[must_use]
    pub const fn times(self, n: u64) -> Self {
        Self::new(self.ticks.saturating_mul(n))
    }

    /// The span doubled once per failure of `failures`, saturating at
    /// `u64::MAX` ticks: the delay of a retry that backs off.
    #[must_use]
    pub const fn doubled(self, failures: Count<Failures>) -> Self {
        match 1_u64.checked_shl(failures.get()) {
            Some(factor) => self.times(factor),
            None => Self::new(u64::MAX),
        }
    }
}

impl TimeSpan<Ms> {
    /// The span as the `i32` a browser timer takes, saturating at
    /// `i32::MAX` milliseconds.
    #[must_use]
    pub fn to_timer_i32(self) -> i32 {
        i32::try_from(self.ticks).unwrap_or(i32::MAX)
    }

    /// The span as a distance between two instants of the page clock.
    #[must_use]
    pub const fn to_fractional(self) -> TimeSpan<FracMs> {
        TimeSpan::new(self.ticks as f64)
    }
}

impl TimeSpan<Ns> {
    /// The span of a measured mean, a float of nanoseconds. A negative or NaN
    /// mean reads as zero, and a mean past `u64::MAX` saturates there.
    #[must_use]
    pub fn from_mean(mean: f64) -> Self {
        Self::new(mean.max(0.0) as u64)
    }
}

impl TimeSpan<FracMs> {
    /// The smaller of the two spans.
    #[must_use]
    pub fn min(self, other: Self) -> Self {
        Self::new(self.ticks.min(other.ticks))
    }

    /// The larger of the two spans.
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        Self::new(self.ticks.max(other.ticks))
    }

    /// The span without its sign.
    #[must_use]
    pub fn abs(self) -> Self {
        Self::new(self.ticks.abs())
    }

    /// The span clamped into `lo ..= hi`, never a panic: a NaN reads as
    /// `lo`, and `hi` wins when the bounds cross.
    #[must_use]
    pub fn clamp(self, lo: Self, hi: Self) -> Self {
        Self::new(self.ticks.max(lo.ticks).min(hi.ticks))
    }

    /// The span rounded to a whole number of milliseconds.
    #[must_use]
    pub fn round(self) -> Self {
        Self::new(self.ticks.round())
    }

    /// The span rounded down to a whole number of milliseconds.
    #[must_use]
    pub fn floor(self) -> Self {
        Self::new(self.ticks.floor())
    }

    /// Whether the span is a finite number.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.ticks.is_finite()
    }

    /// The total order of IEEE 754 over the two spans, so a list of spans
    /// sorts whatever it holds.
    #[must_use]
    pub fn total_cmp(&self, other: &Self) -> Ordering {
        self.ticks.total_cmp(&other.ticks)
    }
}

impl Add for TimeSpan<FracMs> {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.ticks + other.ticks)
    }
}

impl Sub for TimeSpan<FracMs> {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.ticks - other.ticks)
    }
}

impl AddAssign for TimeSpan<FracMs> {
    fn add_assign(&mut self, other: Self) {
        self.ticks += other.ticks;
    }
}

impl SubAssign for TimeSpan<FracMs> {
    fn sub_assign(&mut self, other: Self) {
        self.ticks -= other.ticks;
    }
}

impl Neg for TimeSpan<FracMs> {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.ticks)
    }
}

/// The span scaled by a bare number.
impl Mul<f64> for TimeSpan<FracMs> {
    type Output = Self;
    fn mul(self, factor: f64) -> Self {
        Self::new(self.ticks * factor)
    }
}

/// The span divided by a bare number.
impl Div<f64> for TimeSpan<FracMs> {
    type Output = Self;
    fn div(self, divisor: f64) -> Self {
        Self::new(self.ticks / divisor)
    }
}

/// The ratio of two spans, a bare number.
impl Div for TimeSpan<FracMs> {
    type Output = f64;
    fn div(self, other: Self) -> f64 {
        self.ticks / other.ticks
    }
}

impl std::iter::Sum for TimeSpan<FracMs> {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        Self::new(iter.map(|span| span.ticks).sum())
    }
}

// Every impl below is written by hand. A derive would bound the marker,
// which has no value to clone, compare or hash.

impl<U: TimeUnit> Clone for TimeSpan<U> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<U: TimeUnit> Copy for TimeSpan<U> {}

impl<U: TimeUnit> Default for TimeSpan<U> {
    fn default() -> Self {
        Self::ZERO
    }
}

impl<U: TimeUnit> PartialEq for TimeSpan<U> {
    fn eq(&self, other: &Self) -> bool {
        self.ticks == other.ticks
    }
}

impl<U: TimeUnit> Eq for TimeSpan<U> where U::Repr: Eq {}

impl<U: TimeUnit> PartialOrd for TimeSpan<U> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.ticks.partial_cmp(&other.ticks)
    }
}

impl<U: TimeUnit> Ord for TimeSpan<U>
where
    U::Repr: Ord,
{
    fn cmp(&self, other: &Self) -> Ordering {
        self.ticks.cmp(&other.ticks)
    }
}

impl<U: TimeUnit> Hash for TimeSpan<U>
where
    U::Repr: Hash,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.ticks.hash(state);
    }
}

/// `NAME(n)`, as the hand-written span printed itself.
impl<U: TimeUnit> fmt::Debug for TimeSpan<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple(U::NAME.as_str()).field(&self.ticks).finish()
    }
}

/// The bare number, as `#[serde(transparent)]` writes it.
impl<U: TimeUnit> Serialize for TimeSpan<U> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.ticks.serialize(serializer)
    }
}

/// The bare number, as `#[serde(transparent)]` reads it.
impl<'de, U: TimeUnit> Deserialize<'de> for TimeSpan<U> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        U::Repr::deserialize(deserializer).map(Self::new)
    }
}

/// A frame rate: the frames a canvas showed per second of the page clock, as
/// a status bar reads it. Measured on the page, never stored or sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd)]
pub struct FrameRate(f32);

impl FrameRate {
    /// No frame shown, or too few frames to measure.
    pub const ZERO: Self = Self(0.0);

    /// A rate of `per_second` frames a second.
    #[must_use]
    pub const fn new(per_second: f32) -> Self {
        Self(per_second)
    }

    /// The frames a second.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "span_tests.rs"]
mod tests;
