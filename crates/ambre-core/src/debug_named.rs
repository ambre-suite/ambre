//! The `Debug` bodies the generic newtypes share.
//!
//! A newtype generic over a marker prints the marker's name beside its value.
//! A body written in the impl is compiled once per marker, about 100 bytes of
//! the Main wasm each. These bodies take the name as an argument, so the wasm
//! holds one per value type.

use std::fmt;

use crate::{DebugNames, StaticKey};

/// `name(raw)`, as `debug_tuple` prints a one-field tuple struct.
pub(crate) fn tuple<R: fmt::Debug>(
    name: StaticKey<DebugNames>,
    raw: &R,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    f.debug_tuple(name.as_str()).field(raw).finish()
}

/// `namePos(raw)`, the `Debug` of a position on an axis.
pub(crate) fn pos<R: fmt::Display>(
    name: StaticKey<DebugNames>,
    raw: &R,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    write!(f, "{}Pos({raw})", name.as_str())
}

/// `nameCount(raw)`, the `Debug` of a length along an axis.
pub(crate) fn len<R: fmt::Display>(
    name: StaticKey<DebugNames>,
    raw: &R,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    write!(f, "{}Count({raw})", name.as_str())
}
