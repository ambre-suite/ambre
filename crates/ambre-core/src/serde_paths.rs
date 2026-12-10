//! The serde paths the `define_flag!` macro names, so a crate that expands it
//! needs no serde dependency of its own.

pub use serde::{Deserialize, Deserializer, Serialize, Serializer};
