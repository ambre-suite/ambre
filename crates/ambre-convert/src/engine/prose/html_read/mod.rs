//! HTML into the blocks a paste writes (`features/ambre-spec-prose-clipboard.md`).
//!
//! It runs in the markup module, beside the tree builder, so the Main
//! instance links neither the walk nor the style parser
//! (`ambre-spec-budgets.md section 5`). It answers the blocks Prose's own copy
//! writes and the tables between them, and Prose checks each mark again on
//! the paste. A value
//! this walk keeps already passes that check, so the two never disagree.
//!
//! The tree builder closes implied tags as a browser does. The walk then keeps
//! what an allowlist names: the block elements, the inline elements that are
//! formatting, and a few style declarations. Everything else is dropped, a
//! script and a remote reference included, so nothing a page carries runs or
//! loads. The walk holds its own stack, so a deep tree never recurses.

/// The two entry points: the items of a paste, and a document read whole.
mod document;
/// The marks a paste sets.
mod mark_root;
/// The marks of a run, from its tags and its style.
mod marks;
/// The pictures of a pasted page.
mod picture;
/// The pictures of the RTF half of a Word copy.
mod rtf;
/// The reader and its stacks.
mod state;
/// The tables of a paste and their grid.
mod table;
/// The allowlist of elements, and the loss of an element skipped whole.
mod tags;
/// The spellings of a font size and a colour.
mod values;
/// The walk of the tree.
mod walk;

pub use document::{DocumentRead, ListNesting, read, read_document};
pub(super) use values::{canonical_color, parse_hex, pasted_size};
