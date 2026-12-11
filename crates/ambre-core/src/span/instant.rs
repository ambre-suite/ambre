//! An instant on a time base, and its impls.

use super::*;

/// An instant on the time base `C`: the span since the base's epoch.
///
/// Two instants of one base give the span between them. An instant moves by
/// a span of its base's unit, and by no other. `new` wraps the number, and
/// `get` unwraps it for a foreign API.
pub struct Instant<C: TimeBase> {
    since_epoch: TimeSpan<C::Unit>,
    base: PhantomData<fn() -> C>,
}

impl<C: TimeBase> Instant<C> {
    /// The epoch of the base.
    pub const EPOCH: Self = Self::after_epoch(TimeSpan::ZERO);

    /// The instant `ticks` units after the epoch. The constructor checks
    /// nothing.
    #[must_use]
    pub const fn new(ticks: <C::Unit as TimeUnit>::Repr) -> Self {
        Self::after_epoch(TimeSpan::new(ticks))
    }

    /// The number of units since the epoch, for a foreign API.
    #[must_use]
    pub const fn get(self) -> <C::Unit as TimeUnit>::Repr {
        self.since_epoch.get()
    }

    /// The instant `span` after the epoch.
    #[must_use]
    pub const fn after_epoch(span: TimeSpan<C::Unit>) -> Self {
        Self {
            since_epoch: span,
            base: PhantomData,
        }
    }

    /// The span since the epoch: for the page clock, the phase a periodic
    /// animation reads.
    #[must_use]
    pub const fn since_epoch(self) -> TimeSpan<C::Unit> {
        self.since_epoch
    }
}

impl<C: TimeBase> Instant<C>
where
    C::Unit: TimeUnit<Repr = u64>,
{
    /// The instant `span` after this one, saturating at `u64::MAX`.
    #[must_use]
    pub const fn plus(self, span: TimeSpan<C::Unit>) -> Self {
        Self::new(self.get().saturating_add(span.get()))
    }

    /// The span from `earlier` to this instant, zero when `earlier` is later.
    #[must_use]
    pub const fn since(self, earlier: Self) -> TimeSpan<C::Unit> {
        TimeSpan::new(self.get().saturating_sub(earlier.get()))
    }
}

impl Instant<UnixMs> {
    /// The whole second the instant falls in.
    #[must_use]
    pub const fn to_unix_seconds(self) -> Instant<UnixSec> {
        Instant::after_epoch(self.since_epoch.to_floor::<Sec>())
    }
}

impl Instant<Relayed> {
    /// The span from this instant to `now`, read on the reader's clock, zero
    /// when the reader's clock runs behind the relay's.
    ///
    /// The one place a relay instant meets the reader's clock. Two clocks
    /// drift apart, so the span is good for a display, such as "2 h ago",
    /// and for no rule.
    #[must_use]
    pub const fn age_at(self, now: Instant<UnixMs>) -> TimeSpan<Ms> {
        TimeSpan::new(now.get().saturating_sub(self.get()))
    }
}

impl Instant<PageLoad> {
    /// The instant `span` after this one.
    #[must_use]
    pub fn after(self, span: TimeSpan<FracMs>) -> Self {
        Self::after_epoch(self.since_epoch + span)
    }

    /// The instant `span` before this one.
    #[must_use]
    pub fn before(self, span: TimeSpan<FracMs>) -> Self {
        Self::after_epoch(self.since_epoch - span)
    }

    /// The later of the two instants.
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        Self::after_epoch(self.since_epoch.max(other.since_epoch))
    }
}

impl Instant<SheetDay> {
    /// The Unix epoch, 1970-01-01, as a spreadsheet date.
    pub const UNIX_EPOCH: Self = Self::new(25_569);
}

/// The days from `earlier` to this date, negative when `earlier` is later,
/// saturating at either end of `i64`.
impl Sub for Instant<SheetDay> {
    type Output = TimeSpan<Day>;

    fn sub(self, earlier: Self) -> TimeSpan<Day> {
        TimeSpan::new(self.get().saturating_sub(earlier.get()))
    }
}

impl Instant<SheetDateTime> {
    /// The instant `unix_days` after the Unix epoch.
    #[must_use]
    pub fn from_unix_days(unix_days: TimeSpan<FracDay>) -> Self {
        Self::new(unix_days.get() + Instant::<SheetDay>::UNIX_EPOCH.get() as f64)
    }

    /// The day it falls on, its time of day dropped. A serial past either
    /// end of `i64` saturates there, and a NaN reads as the epoch.
    #[must_use]
    pub fn day(self) -> Instant<SheetDay> {
        Instant::new(self.get().floor() as i64)
    }

    /// The time of day, a span from 0 up to 1 day.
    #[must_use]
    pub fn time_of_day(self) -> TimeSpan<FracDay> {
        TimeSpan::new(self.get() - self.get().floor())
    }
}

/// The span from `earlier` to this instant, negative when `earlier` is
/// later.
impl Sub for Instant<PageLoad> {
    type Output = TimeSpan<FracMs>;

    fn sub(self, earlier: Self) -> TimeSpan<FracMs> {
        self.since_epoch - earlier.since_epoch
    }
}

impl<C: TimeBase> Clone for Instant<C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C: TimeBase> Copy for Instant<C> {}

impl<C: TimeBase> Default for Instant<C> {
    fn default() -> Self {
        Self::EPOCH
    }
}

impl<C: TimeBase> PartialEq for Instant<C> {
    fn eq(&self, other: &Self) -> bool {
        self.since_epoch == other.since_epoch
    }
}

impl<C: TimeBase> Eq for Instant<C> where TimeSpan<C::Unit>: Eq {}

impl<C: TimeBase> PartialOrd for Instant<C> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.since_epoch.partial_cmp(&other.since_epoch)
    }
}

impl<C: TimeBase> Ord for Instant<C>
where
    TimeSpan<C::Unit>: Ord,
{
    fn cmp(&self, other: &Self) -> Ordering {
        self.since_epoch.cmp(&other.since_epoch)
    }
}

impl<C: TimeBase> Hash for Instant<C>
where
    TimeSpan<C::Unit>: Hash,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.since_epoch.hash(state);
    }
}

/// `NAME(n)`, as the hand-written instant printed itself.
impl<C: TimeBase> fmt::Debug for Instant<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple(C::NAME.as_str()).field(&self.get()).finish()
    }
}

/// The bare number of units since the epoch.
impl<C: TimeBase> fmt::Display for Instant<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.get().fmt(f)
    }
}

/// The bare number, as `#[serde(transparent)]` writes it.
impl<C: TimeBase> Serialize for Instant<C> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.since_epoch.serialize(serializer)
    }
}

/// The bare number, as `#[serde(transparent)]` reads it.
impl<'de, C: TimeBase> Deserialize<'de> for Instant<C> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        TimeSpan::deserialize(deserializer).map(Self::after_epoch)
    }
}
