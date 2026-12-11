//! The std and serde impls of the four index types, written by hand.

use super::*;

// By hand, every impl below: a derive would bound the marker, which has no
// value to clone, order, hash or print. Equality alone is derived, for the
// reason the doc of `Axis` gives.

impl<A: Axis> Clone for Pos<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A: Axis> Copy for Pos<A> {}

impl<A: Axis> Default for Pos<A> {
    fn default() -> Self {
        Self::new(0)
    }
}

impl<A: Axis> PartialOrd for Pos<A> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<A: Axis> Ord for Pos<A> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.raw.cmp(&other.raw)
    }
}

impl<A: Axis> Hash for Pos<A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

/// `NAME` and the kind, then the bare integer: `RowCount(3)`.
impl<A: Axis> fmt::Debug for Pos<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}Pos({})", A::NAME.as_str(), self.raw)
    }
}

/// The bare integer, so the wire keeps its bytes.
impl<A: Axis> Serialize for Pos<A> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.raw.serialize(serializer)
    }
}

impl<'de, A: Axis> Deserialize<'de> for Pos<A> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        u32::deserialize(deserializer).map(Self::new)
    }
}

impl<A: Axis> Clone for Len<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A: Axis> Copy for Len<A> {}

impl<A: Axis> Default for Len<A> {
    fn default() -> Self {
        Self::new(0)
    }
}

impl<A: Axis> PartialOrd for Len<A> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<A: Axis> Ord for Len<A> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.raw.cmp(&other.raw)
    }
}

impl<A: Axis> Hash for Len<A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

/// `NAME` and the kind, then the bare integer: `RowCount(3)`. The kind
/// stays `Count`, the name the hand-written types printed: a redacted
/// plaintext prints its len as `ByteCount(n)`, and tests read that output.
impl<A: Axis> fmt::Debug for Len<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}Count({})", A::NAME.as_str(), self.raw)
    }
}

/// The bare integer, so the wire keeps its bytes.
impl<A: Axis> Serialize for Len<A> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.raw.serialize(serializer)
    }
}

impl<'de, A: Axis> Deserialize<'de> for Len<A> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        u32::deserialize(deserializer).map(Self::new)
    }
}

impl<A: Axis> Clone for Delta<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A: Axis> Copy for Delta<A> {}

impl<A: Axis> Default for Delta<A> {
    fn default() -> Self {
        Self::new(0)
    }
}

impl<A: Axis> PartialOrd for Delta<A> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<A: Axis> Ord for Delta<A> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.raw.cmp(&other.raw)
    }
}

impl<A: Axis> Hash for Delta<A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

/// `NAME` and the kind, then the bare integer: `RowCount(3)`.
impl<A: Axis> fmt::Debug for Delta<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}Delta({})", A::NAME.as_str(), self.raw)
    }
}

/// The bare integer, so the wire keeps its bytes.
impl<A: Axis> Serialize for Delta<A> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.raw.serialize(serializer)
    }
}

impl<'de, A: Axis> Deserialize<'de> for Delta<A> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        i64::deserialize(deserializer).map(Self::new)
    }
}

impl<A: Axis> Clone for Span<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A: Axis> Copy for Span<A> {}

impl<A: Axis> Default for Span<A> {
    fn default() -> Self {
        Self::new(Pos::ZERO, Pos::ZERO)
    }
}

impl<A: Axis> Hash for Span<A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.start.hash(state);
        self.end.hash(state);
    }
}

/// `NAME` and the kind, then both ends: `RowSpan { start: .., end: .. }`.
impl<A: Axis> fmt::Debug for Span<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}Span {{ start: {:?}, end: {:?} }}",
            A::NAME.as_str(),
            self.start,
            self.end
        )
    }
}
