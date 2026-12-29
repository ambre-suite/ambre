//! The special characters the picker lists, and their names
//! (`features/ambre-spec-prose-special-characters.md section 3`).

/// The signs of the arrows.
mod arrows;
/// The groups, the names and the search.
mod list;
pub use list::{NamedSign, SignGroup, all, code_of, name_of, search};
/// The letters a keyboard lacks.
mod letters;
/// The signs of the units, the references, the shapes and the music.
mod marks;
/// The signs of the mathematics.
mod maths;
/// The signs of the money.
mod money;
/// The punctuation and the spaces.
mod punctuation;
