// ambre-prose/src/ui/a11y.rs
// ============================================================================
// What a screen reader hears of the page (`ambre-spec-accessibility.md`,
// `CHROME-023`). The focused unit of a page is the block that holds the
// caret: its kind, then its text.
//
// The host announces it when the caret enters another block. A move inside
// the block says nothing, or each arrow press would read the paragraph again.
// ============================================================================

use crate::message::BlockType;

use crate::message::BlockId;
use crate::ui::state::ProseUiState;

/// The longest text an announcement carries. A long paragraph is announced
/// by its start, not read whole each time the caret enters it.
const TEXT_LIMIT: usize = 200;

impl ProseUiState {
    /// The block that holds the caret, and what a screen reader hears of it.
    /// `None` without a caret, or while no layout carries its block yet.
    #[must_use]
    pub fn caret_announcement(&self) -> Option<(BlockId, String)> {
        let block = self.cursor?.block_id;
        let laid = self.block_layout(block).map(|b| b.block_type);
        let in_cell = laid.is_none() && self.cell_run(block).is_some();
        let text = self
            .shown_text(block)
            .or_else(|| self.run_of(block).map(|run| run.text().to_owned()));
        if laid.is_none() && !in_cell && text.is_none() {
            return None;
        }
        let kind = match laid {
            Some(BlockType::Heading) => ambre_commands::tr!("Heading", "Titre"),
            Some(BlockType::ListItem) => {
                ambre_commands::tr!("List item", "\u{c9}l\u{e9}ment de liste")
            }
            Some(BlockType::CodeBlock) => ambre_commands::tr!("Code", "Code"),
            Some(BlockType::Image) => ambre_commands::tr!("Image", "Image"),
            Some(BlockType::Toc) => {
                ambre_commands::tr!("Table of contents", "Table des mati\u{e8}res")
            }
            Some(BlockType::Table | BlockType::TableRow | BlockType::TableCell) => {
                ambre_commands::tr!("Table cell", "Cellule de tableau")
            }
            Some(BlockType::PageBreak | BlockType::HRule) => {
                ambre_commands::tr!("Separator", "S\u{e9}parateur")
            }
            Some(BlockType::Paragraph) | None if in_cell => {
                ambre_commands::tr!("Table cell", "Cellule de tableau")
            }
            Some(BlockType::Paragraph) | None => ambre_commands::tr!("Paragraph", "Paragraphe"),
        };
        let text = text.unwrap_or_default();
        let text = text.trim();
        let said = if text.is_empty() {
            format!("{kind}, empty")
        } else {
            let start: String = text.chars().take(TEXT_LIMIT).collect();
            format!("{kind}, {start}")
        };
        Some((block, said))
    }
}

/// The misspelled word the caret sits in, as the misspelling announcement
/// names it: its block and its range.
pub type AnnouncedWord = (BlockId, ambre_core::index::Span<crate::message::DocChar>);

impl ProseUiState {
    /// The misspelled word the caret sits in, and what a screen reader hears
    /// of it: the word, then that it is misspelled (`PROSE-UI-454`). `None`
    /// when the caret sits in no misspelled word.
    #[must_use]
    pub fn misspelling_announcement(&self) -> Option<(AnnouncedWord, String)> {
        let (block, range) = self.misspelling_at_caret()?;
        let text = self.shown_text(block)?;
        let word: String = text
            .chars()
            .skip(range.start.to_usize())
            .take(range.len().to_usize())
            .collect();
        let said = ambre_commands::trf!("{word}, misspelled", "{word}, faute d'orthographe");
        Some(((block, range), said))
    }
}

/// The unit tests of the `a11y` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "a11y_tests.rs"]
mod tests;
