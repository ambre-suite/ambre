//! Index families: a position, a len, a difference and a span, one generic
//! type each over an axis marker.
//!
//! A row number, a number of rows and the gap between two rows are three
//! quantities. A bare integer lets one stand for another, and a row passed
//! where a column is expected compiles. Each type here takes the axis as its
//! parameter, so `Pos<Row>` never mixes with `Pos<Col>`. Each carries only the
//! arithmetic the domain allows (`ai/ambre-rust-style.md`, the newtype rule).
//!
//! ```
//! use ambre_core::index::{Axis, Delta, Len, Pos, Span};
//!
//! /// A line of a list.
//! #[derive(PartialEq, Eq)]
//! enum Line {}
//! impl Axis for Line {
//!     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Line");
//! }
//!
//! let first = Pos::<Line>::new(2);
//! let last = first + Len::new(3);
//! assert_eq!(last - first, Delta::new(3));
//! assert_eq!(Span::new(first, last).into_iter().count(), 3);
//! ```
//!
//! The operators are the ones a position allows:
//!
//! | Expression | Result | On overflow |
//! | :--- | :--- | :--- |
//! | `Pos + Len` | `Pos` | saturates |
//! | `Pos - Len` | `Pos` | saturates at zero |
//! | `Pos + Delta` | `Pos` | clamps to the axis |
//! | `Pos - Pos` | `Delta` | exact, in the wider signed type |
//! | `Delta::from_len(len)` | `Delta` | exact |
//! | `pos.checked_sub(len)` | `Option<Pos>` | `None` |
//! | `Len + Len` | `Len` | saturates |
//! | `pos.checked_offset(delta)` | `Option<Pos>` | `None` |
//! | `pos.saturating_offset(delta)` | `Pos` | clamps to the axis |
//!
//! `Pos + Pos` does not compile. No type derefs to its integer. None converts
//! from it through `From`: `new` wraps it, and `get` unwraps it for the call
//! into a foreign API. Each of `Pos`, `Len` and `Delta` serialises as its
//! bare integer, the shape `#[serde(transparent)]` writes.
//!
//! Every axis is 32 bits wide. A position or a len is a `u32`, and a
//! difference is an `i64`, which holds the gap between any two positions.
//! Postcard writes a `u32` and a `usize` of one value as the same varint, and
//! JSON writes the same digits. So an axis that held a `usize` before keeps
//! its bytes on the wire and in the store, for every value a 32-bit axis
//! holds. The client is wasm32, where a `usize` is 32 bits too.
//!
//! [`IdxVec`] takes its position in `[]`, as a slice takes a `usize`. The
//! operator panics past the end, as a slice index does. The workspace forbids
//! that panic outside a test, so production code calls `get`, which returns
//! an `Option`.
//!
//! A span is half-open, and no position lies past `MAX`. So
//! `pos.through(MAX)` stops before `MAX` and leaves it out, and
//! `MAX.through(MAX)` is empty. No Ambre axis reaches its top, so no caller
//! loses a position it holds.
//!
//! The span exists because `core::iter::Step` is unstable (tracking issue
//! rust-lang/rust#73121), so a `Range` of a newtype cannot iterate. When
//! `Step` reaches stable, implement it for [`Pos`], replace [`Span`] with
//! `Range`, and delete [`Span`].
//!
//! An axis opts in to more through a capability trait:
//!
//! | Trait | What the axis gets |
//! | :--- | :--- |
//! | [`Numbered`] | the number a reader sees for a position |
//! | [`Shown`] | the `Display` of a len |
//! | [`Circular`] | [`Pos::wrapped`], a move that wraps at either end |
//! | [`MeasuresAs`] | the crossing of a len to an axis that counts the same thing |
//! | [`MapsTo`] | the crossing of a position and a span as well |

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::iter::Sum;
use std::marker::PhantomData;
use std::ops::{Add, AddAssign, Index, IndexMut, Range, Sub, SubAssign};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::mode::StepDirection;

/// The axis marker, and the capability traits an axis opts in to.
mod axis;
/// The signed gap between two positions: [`Delta`].
mod delta;
/// The std and serde impls of the four index types.
mod impls;
/// A number of positions on an axis: [`Len`].
mod len;
/// The operators a position, a len and a delta allow.
mod ops;
/// A position on an axis: [`Pos`].
mod pos;
/// A half-open run of positions: [`Span`].
mod span;
/// A list indexed by a position: [`IdxVec`].
mod vec;

pub use vec::IdxVec;

pub use axis::{Axis, Circular, MapsTo, MeasuresAs, Numbered, Shown};
pub use delta::Delta;
pub use len::Len;
pub use pos::Pos;
pub use span::Span;

/// The unit tests of this module.
#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;
