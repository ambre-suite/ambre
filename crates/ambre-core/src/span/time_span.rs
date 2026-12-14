//! A span of time in one unit, its arithmetic and its serde form.

use super::*;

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

impl TimeSpan<Months> {
    /// The two spans together, held at either end of `i64`.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self::new(self.ticks.saturating_add(other.ticks))
    }
}
