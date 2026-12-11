//! How many members a document has: routing metadata the relay counts.

use std::fmt;

use crate::NarrowCount;
use crate::count::Count;
use crate::refused::{Refused, Refuses};

/// The members on a document, as the relay counts them. More than one means
/// the document is shared.
///
/// The wire carries the bare 32-bit count. A store counts in 64 bits;
/// [`TryFrom<i64>`] is the one checked way in from there.
pub enum Members {}

impl NarrowCount for Members {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("MemberCount");
}

impl Count<Members> {
    /// The count of a document no one shares.
    pub const ONE: Self = Self::new(1);

    /// Whether more than one member holds the document.
    #[must_use]
    pub const fn is_shared(self) -> bool {
        self.get() > 1
    }
}

/// A store's count that is not one: negative, or past 32 bits. The error
/// echoes the store's `i64`.
impl Refuses for Members {
    type Raw = i64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("MemberCountError");

    fn message(raw: &Self::Raw, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a member count of {raw} does not fit 32 bits")
    }
}

impl TryFrom<i64> for Count<Members> {
    type Error = Refused<Members>;

    fn try_from(n: i64) -> Result<Self, Self::Error> {
        u32::try_from(n).map(Self::new).map_err(|_| Refused::new(n))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "member_count_tests.rs"]
mod tests;
