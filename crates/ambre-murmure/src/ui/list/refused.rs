//! The line that says a saved copy of older messages was thrown away (the
//! Murmure segments spec, `MURMURE-239`).

use super::row::{BodyInk, RowWords};
use ambre_core::Byte;
use ambre_core::id::{Id, Segment, User};
use ambre_core::index::Span;

/// What follows the line and opens its details (`MURMURE-1003`).
pub const DETAILS: ambre_commands::TitleWords = ambre_commands::words!("Details");

/// A saved copy a member refused and the relay threw away. A key no member
/// holds any more names nobody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefusedCopy {
    /// The segment the copy held.
    pub segment: Id<Segment>,
    /// Who made it.
    pub author: Option<Id<User>>,
    /// Whose device refused it.
    pub reporter: Option<Id<User>>,
}

impl RefusedCopy {
    /// The words of the line. They name who made the copy when `name` does,
    /// and offer the details then: with no name there is nothing to add.
    pub(super) fn words(&self, name: Option<String>) -> RowWords {
        let (body, action) = match name {
            Some(name) => {
                let told = ambre_commands::trf!(
                    "{name}'s copy of older messages did not match, and was thrown away. No message is lost.",
                    name = name
                );
                let start = told.len().saturating_add(1);
                let body = format!("{told} {}", ambre_commands::shown(&DETAILS));
                let action = Span::<Byte>::from_usize_range(start..body.len());
                (body, Some(action))
            }
            None => (
                ambre_commands::tr!(
                    "A copy of older messages did not match, and was thrown away. No message is lost."
                )
                .to_owned(),
                None,
            ),
        };
        RowWords {
            action,
            ..RowWords::line(body, BodyInk::Muted)
        }
    }
}
