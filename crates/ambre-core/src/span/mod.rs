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

/// The time bases: the clock an instant was read on, and its epoch.
mod bases;
/// The count of failures a retry backs off by: [`Failures`].
mod failures;
/// The frames a canvas showed per second: [`FrameRate`].
mod frame_rate;
/// An instant on a time base: [`Instant`].
mod instant;
/// The signed 64-bit stored form of a count: [`StoredAsI64`].
mod stored;
/// A span of time in one unit: [`TimeSpan`].
mod time_span;
/// The units of time, and the number each counts its ticks in.
mod units;

pub use instant::Instant;
pub use stored::{LamportStamp, StoredAsI64, stored_as_i64};

pub use bases::{Authored, PageLoad, Relayed, SheetDateTime, SheetDay, TimeBase, UnixMs, UnixSec};
pub use failures::Failures;
pub use frame_rate::FrameRate;
pub use time_span::TimeSpan;
use units::sealed;
pub use units::{ClockTick, ClockUnit, Day, FracDay, FracMs, Months, Ms, Ns, Sec, Tick, TimeUnit};

/// The unit tests of this module.
#[cfg(test)]
#[path = "span_tests.rs"]
mod tests;
