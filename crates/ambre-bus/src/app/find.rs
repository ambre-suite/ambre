//! A search and its matches (`ambre-spec-find.md`). Prose, Trame and Toile
//! each run a search. Each sends one [`FindQuery`] shape over options of its
//! own, and each reports a list with one match current in it.
//!
//! The index and the total travel side by side on the wire and into the
//! "k/n" counter. One family keeps a match index apart from a count, and
//! from every other index a search event carries.

pub use ambre_core::search::{FindText, Match};

/// One find: its text and the refinements it applies (`ambre-spec-find.md`
/// section 3). The shape is one; each application declares its own options,
/// and every set opens on the case.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FindQuery<O> {
    pub text: FindText,
    pub options: O,
}

impl<O> FindQuery<O> {
    /// The query for `text` under `options`.
    #[must_use]
    pub fn new(text: FindText, options: O) -> Self {
        Self { text, options }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
