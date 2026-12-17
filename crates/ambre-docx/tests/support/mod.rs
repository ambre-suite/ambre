//! What the round-trip tests of the codec share.

#![allow(dead_code, reason = "each test file uses its own share of the helpers")]

use ambre_docx::model::WordDocument;

/// The document with no style. The writer writes the styles of its roles
/// beside a document's own, and this property is about the rest of the
/// model.
pub fn styleless(document: WordDocument) -> WordDocument {
    document.without_styles()
}

/// Whether every style of `before`, and its defaults, read back unchanged in
/// `after`, the writer's own styles beside them (`PROSE-IO-133`).
pub fn keeps_styles(before: &WordDocument, after: &WordDocument) -> bool {
    if before.styles.is_empty() {
        return true;
    }
    before.default_run == after.default_run
        && before.default_paragraph == after.default_paragraph
        && before
            .styles
            .iter()
            .all(|style| after.styles.contains(style))
}
