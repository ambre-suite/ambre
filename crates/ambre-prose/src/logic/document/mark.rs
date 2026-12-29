//! The inline mark registry: what a mark key means, how its value is spelled,
//! and what an adjacent insertion does to it
//! (`ambre-spec-prose-schema.md section 3`).
//!
//! [`expand_type_for`] is the one place a mark's expansion behaviour is decided
//! (`PROSE-007`). `configure` builds the document's whole style configuration
//! from it. A call site cannot pick a different policy for the same key,
//! because it never states one.

use crate::message::MarkKey;
// The three flags the intermediate form names live in its crate.
use ambre_core::crdt::CrdtName;
pub use ambre_prose_form::{InlineCode, Subscript, Superscript};
use loro::{ExpandType, LoroDoc, StyleConfig, StyleConfigMap};

// The value grammar lives on the bus, so a command carries a checked value.
pub use crate::message::mark::{
    FONT_SIZE_MAX, MarkRoot, MarkValue, MarkValueError, canonical_color, canonical_number,
    canonical_value, parse_color, parse_font_size, read_font_size, validate_value,
};

/// Where the cascade sets a run against the baseline. A run that carries
/// both marks is raised (`PROSE-FEAT-174`), so the two never hold at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Script {
    /// On the baseline.
    #[default]
    Baseline,
    /// Raised above it.
    Raised,
    /// Lowered below it.
    Lowered,
}

/// The formatting keys: the mark's value is the formatting itself, and an
/// insertion at the edge of the range takes the formatting with it.
///
/// `ClearSelectionMarks` removes exactly these. A comment, a suggestion, a
/// footnote and a cross reference are anchors rather than formatting, and each
/// has a feature that owns its removal.
pub const FORMATTING_KEYS: [MarkRoot; 18] = [
    MarkRoot::Bold,
    MarkRoot::Regular,
    MarkRoot::Italic,
    MarkRoot::Underline,
    MarkRoot::Strike,
    MarkRoot::Upright,
    MarkRoot::NoUnderline,
    MarkRoot::NoStrike,
    MarkRoot::Caps,
    MarkRoot::Superscript,
    MarkRoot::Subscript,
    MarkRoot::Code,
    MarkRoot::Link,
    MarkRoot::Ink,
    MarkRoot::Highlight,
    MarkRoot::FontSize,
    MarkRoot::FontFamily,
    MarkRoot::CharStyle,
];

/// The keys whose value is an identifier or a record, and which therefore must
/// never swallow an adjacent insertion.
///
/// Loro reads a key of the shape `a:b` under its root `a`. The one entry `f`
/// therefore covers `f:pn`, `f:pc`, `f:dt` and `f:ti`.
const ANCHOR_KEYS: [MarkRoot; 7] = [
    MarkRoot::Link,
    MarkRoot::Comment,
    MarkRoot::Insertion,
    MarkRoot::Deletion,
    MarkRoot::Footnote,
    MarkRoot::CrossRef,
    MarkRoot::Field,
];

/// The roots a command of their own owns: a comment, a suggestion, a
/// footnote, a cross reference and a header field. The link is an anchor too,
/// and the one the style path writes.
const OWNED_ROOTS: [MarkRoot; 6] = [
    MarkRoot::Comment,
    MarkRoot::Insertion,
    MarkRoot::Deletion,
    MarkRoot::Footnote,
    MarkRoot::CrossRef,
    MarkRoot::Field,
];

/// Whether a key belongs to an anchor its own command writes and removes, so
/// the style path must refuse it (`PROSE-FEAT-298`, `PROSE-FEAT-299`).
#[must_use]
pub fn is_owned_anchor(mark_key: &MarkKey) -> bool {
    MarkRoot::of(mark_key).is_some_and(|root| OWNED_ROOTS.contains(&root))
}

/// The expansion an insertion at the edge of a mark gets.
///
/// Total over every key (`PROSE-090`): a key no build knows answers the
/// default, which is what a formatting mark does. A panic here would kill the
/// worker over a document written by a newer client.
#[must_use]
pub fn expand_type_for(mark_key: &MarkKey) -> ExpandType {
    // A key of the shape `a:b` belongs to the registry entry `a`, which is how
    // Loro itself resolves one.
    MarkRoot::of(mark_key).map_or(ExpandType::After, expand_of)
}

/// The expansion of a mark under `root`.
fn expand_of(root: MarkRoot) -> ExpandType {
    if ANCHOR_KEYS.contains(&root) {
        ExpandType::None
    } else {
        ExpandType::After
    }
}

/// Whether a command may write a mark under this key.
///
/// The CRDT engine holds a configuration per registered root and refuses every
/// other key. A command that names one is therefore refused rather than
/// silently dropped. The check sits here, so the refusal names the registry
/// rather than the engine.
#[must_use]
pub fn is_registered(mark_key: &MarkKey) -> bool {
    MarkRoot::of(mark_key).is_some()
}

/// Teach a document the expansion policy of every registered key
/// (`PROSE-007`).
///
/// Called once, at construction, before any mark is written. Every policy comes
/// from [`expand_type_for`], so the registry has one author.
///
/// Each key is registered under its own root, because `StyleConfigMap` refuses
/// a key holding the separator and resolves `a:b` under `a` anyway.
pub(crate) fn configure(doc: &LoroDoc) {
    let mut styles = StyleConfigMap::new();
    for &root in MarkRoot::ALL {
        styles.insert(
            root.as_str().into(),
            StyleConfig {
                expand: expand_of(root),
            },
        );
    }
    doc.config_text_style(styles);
}

/// A value for a test command, checked as the text of a link, which takes any
/// text. The Logic thread checks the value again under the key the command
/// names, which is what the test exercises.
#[cfg(test)]
pub(crate) fn test_value(raw: &str) -> MarkValue {
    validate_value(&MarkRoot::Link.key(), Some(raw)).expect("a link takes any text")
}

/// The unit tests of the `mark` module.
#[cfg(test)]
#[path = "mark_tests.rs"]
mod tests;
