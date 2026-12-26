//! What a document holds under the key of a setting.

use ambre_client_core::CellFloat;
use ambre_core::{Bounded, Free, Validated};

/// The value of a key, free of any CRDT type.
#[derive(Clone, Debug, PartialEq)]
pub enum Stored {
    Text(String),
    Number(f64),
}

impl Stored {
    /// The text a person wrote. An empty one is no text.
    pub(super) fn words<V: Free>(&self) -> Option<Validated<V>> {
        match self {
            Self::Text(text) if !text.is_empty() => Some(Validated::new(text.as_str())),
            _ => None,
        }
    }

    pub(super) fn number(&self) -> Option<Bounded<CellFloat>> {
        match self {
            Self::Number(value) => Bounded::new(*value),
            Self::Text(_) => None,
        }
    }

    /// A whole number, which a colour and a share are.
    pub(super) fn whole(&self) -> Option<u32> {
        let Self::Number(value) = self else {
            return None;
        };
        let holds = value.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(value);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the value is whole and inside the range of a u32"
        )]
        holds.then_some(*value as u32)
    }
}
