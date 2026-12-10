//! The signed 64-bit form a CRDT or a Postgres column stores a count in, and the Lamport stamp.

use super::*;

/// A whole count that a CRDT or a Postgres `BIGINT` stores as a signed
/// 64-bit integer, since neither has an unsigned one.
///
/// An implementor names its count once; the two conversions are shared.
pub trait StoredAsI64: Copy {
    /// The unsigned count the value holds.
    fn stored_count(self) -> u64;

    /// The value of the unsigned count `count`.
    fn from_stored_count(count: u64) -> Self;

    /// The value as the store holds it, saturating at `i64::MAX`.
    fn to_i64_saturating(self) -> i64 {
        i64::try_from(self.stored_count()).unwrap_or(i64::MAX)
    }

    /// A value the store held. A negative value, which no writer stores,
    /// reads as zero: the epoch of an instant, before every write for a
    /// stamp.
    fn from_i64(stored: i64) -> Self {
        Self::from_stored_count(u64::try_from(stored).unwrap_or(0))
    }
}

impl<C: TimeBase> StoredAsI64 for Instant<C>
where
    C::Unit: TimeUnit<Repr = u64>,
{
    fn stored_count(self) -> u64 {
        self.get()
    }

    fn from_stored_count(count: u64) -> Self {
        Self::new(count)
    }
}

/// A logical instant: the Lamport time a CRDT operation carries.
///
/// It counts operations, never milliseconds, so it has no time base and
/// moves by no span. Unlike an [`Instant<Authored>`], a rule may order on
/// it: a write made after another was seen carries a greater stamp. Two
/// concurrent writes may share one, so such a rule breaks the tie on
/// something else. So it is no [`crate::Seq`]: many peers issue stamps, and
/// two may hand out one value.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct LamportStamp(u64);

impl fmt::Display for LamportStamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl LamportStamp {
    /// Wraps a raw value. The constructor checks nothing.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the raw value.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl StoredAsI64 for LamportStamp {
    fn stored_count(self) -> u64 {
        self.0
    }

    fn from_stored_count(count: u64) -> Self {
        Self(count)
    }
}

/// A [`StoredAsI64`] value as a signed 64-bit integer, for a value a
/// document already stores that way:
/// `#[serde(with = "ambre_core::span::stored_as_i64")]`. A varint codec
/// spells a signed and an unsigned integer apart, so the field keeps the
/// bytes it was frozen with.
pub mod stored_as_i64 {
    use super::StoredAsI64;
    use serde::{Deserialize, Deserializer, Serializer};

    /// Writes the value as the `i64` the document holds.
    ///
    /// # Errors
    /// The serializer's own.
    pub fn serialize<T: StoredAsI64, S: Serializer>(
        value: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_i64(value.to_i64_saturating())
    }

    /// Reads the `i64` the document holds.
    ///
    /// # Errors
    /// The deserializer's own.
    pub fn deserialize<'de, T: StoredAsI64, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<T, D::Error> {
        i64::deserialize(deserializer).map(T::from_i64)
    }
}
