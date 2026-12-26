//! The settings of the part a section break opens
//! (`ambre-spec-prose-schema.md section 5`).

use loro::TreeID;

use super::ProseState;
use super::document;
use super::outcome::{ProseOutcome, block_id};
use crate::message::{ProseRefusal, SectionEdit};

impl ProseState {
    /// The parts of the document, in the order of the text (`PROSE-180`).
    #[must_use]
    pub fn sections(&self) -> Vec<document::section::Section> {
        document::section::read_sections(&self.doc, &self.roots)
    }

    /// Write one setting of the part the break `id` opens (`PROSE-183`).
    pub(super) fn set_section(&mut self, id: &TreeID, edit: SectionEdit) -> ProseOutcome {
        let sections = self.sections();
        let before = sections
            .iter()
            .zip(sections.iter().skip(1))
            .find(|(_, part)| part.opened_by == Some(*id))
            .map(|(before, _)| before.page);
        let tree = document::blocks(&self.doc);
        let attrs = document::node_of(&tree, id).and_then(|node| document::attrs_at(&node));
        let (Some(before), Some(attrs)) = (before, attrs) else {
            return ProseOutcome::refused(ProseRefusal::NotASectionBreak(block_id(*id)));
        };
        if let Err(e) = document::section::write_section(&attrs, edit, before) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }
}

/// The tests of the section commands: the merges, the undo and the places a
/// break may not stand.
#[cfg(test)]
#[path = "sections_tests.rs"]
mod tests;
