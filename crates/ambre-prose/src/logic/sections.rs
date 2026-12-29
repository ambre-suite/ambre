//! The settings of the part a section break opens
//! (`ambre-spec-prose-schema.md section 5`).

use loro::TreeID;

use super::ProseState;
use super::document;
use super::outcome::{ProseOutcome, block_id};
use super::text::{marked_runs, write_runs};
use crate::message::{DocChar, FirstPage, PageEdit, ProseRefusal, SectionBands, SectionEdit};
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::{Len, Pos};

impl ProseState {
    /// The parts of the document, in the order of the text (`PROSE-180`).
    #[must_use]
    pub fn sections(&self) -> Vec<document::section::Section> {
        document::section::read_sections(&self.doc, &self.roots)
    }

    /// The page of the part that holds `block`.
    pub(super) fn page_at(&self, block: &TreeID) -> document::PageFormat {
        let sections = self.sections();
        let first = self.page_format();
        let tree = document::blocks(&self.doc);
        let Some(root) = document::body_root(&tree, *block).filter(|_| sections.len() > 1) else {
            return first;
        };
        document::roots(&tree)
            .into_iter()
            .take_while(|id| *id != root)
            .filter_map(|id| sections.iter().find(|part| part.opened_by == Some(id)))
            .last()
            .map_or(first, |part| part.page)
    }

    /// Write one setting of the part the break `id` opens (`PROSE-183`).
    pub(super) fn set_section(&mut self, id: &TreeID, edit: SectionEdit) -> ProseOutcome {
        let sections = self.sections();
        let before = sections
            .iter()
            .zip(sections.iter().skip(1))
            .find(|(_, part)| part.opened_by == Some(*id))
            .map(|(before, _)| *before);
        let tree = document::blocks(&self.doc);
        let attrs = document::node_of(&tree, id).and_then(|node| document::attrs_at(&node));
        let (Some(before), Some(attrs)) = (before, attrs) else {
            return ProseOutcome::refused(ProseRefusal::NotASectionBreak(block_id(*id)));
        };
        if edit == SectionEdit::Bands(SectionBands::Own)
            && let Err(e) = self.copy_bands(id, &before.bands)
        {
            return Self::err_write(e);
        }
        if let Err(e) = document::section::write_section(&attrs, edit, before.page) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Give the part the break `id` opens a copy of the bands it drew so far,
    /// while its own are untouched (`PROSE-FEAT-555`). A part that had bands of
    /// its own before finds them again.
    fn copy_bands(&self, id: &TreeID, drawn: &document::Bands) -> Result<(), document::WriteError> {
        let tree = document::blocks(&self.doc);
        let Some(own) = document::section::bands_of_break(&tree, id) else {
            return Ok(());
        };
        let blocks = [own.header, own.footer, own.header_first, own.footer_first];
        let written = blocks
            .iter()
            .filter_map(|band| self.body_of(&band.block?))
            .any(|body| body.len_unicode() > 0);
        if written
            || own.header_enabled.is_on()
            || own.footer_enabled.is_on()
            || own.different_first_page != FirstPage::SameAsRest
        {
            return Ok(());
        }
        for (from, to) in [(drawn.header, own.header), (drawn.footer, own.footer)] {
            let (Some(from), Some(to_block)) = (from.block, to.block) else {
                continue;
            };
            if let (Some(source), Some(target)) = (self.body_of(&from), self.body_of(&to_block)) {
                let len = Len::<DocChar>::of(source.len_unicode()).as_end();
                let runs = marked_runs(&source, ambre_core::index::Span::new(Pos::ZERO, len));
                write_runs(&target, Pos::<DocChar>::ZERO, &runs)?;
                self.carry_style(&from, &to_block)?;
            }
        }
        for (band, shown, target) in [
            (drawn.header, drawn.header_enabled, own.header),
            (drawn.footer, drawn.footer_enabled, own.footer),
        ] {
            let register = target
                .block
                .and_then(|block| document::section::band_register(&tree, &block));
            let Some(register) = register else { continue };
            register.insert(document::BandKey::Enabled, shown.is_on())?;
            if let Some(align) = document::BandAlign::of(band.align) {
                register.insert(document::BandKey::Align, align.as_str())?;
            }
        }
        Ok(())
    }

    /// Write one change of the page into every part, in one commit
    /// (`PROSE-UI-764`). One part it leaves no room for text in refuses it
    /// whole.
    pub(super) fn set_every_page(&mut self, edit: PageEdit) -> ProseOutcome {
        let sections = self.sections();
        let mut wanted = Vec::with_capacity(sections.len());
        for section in &sections {
            match document::section::page_with(section.page, edit) {
                Ok(page) => wanted.push(page),
                Err(e) => return Self::err_write(e),
            }
        }
        if sections
            .iter()
            .zip(&wanted)
            .all(|(section, page)| section.page == *page)
        {
            return ProseOutcome::nothing();
        }
        if let Some(first) = wanted.first()
            && self.page_format() != *first
            && !document::write_whole_page_format(&self.doc, *first)
        {
            return ProseOutcome::refused(ProseRefusal::PageWithoutContent);
        }
        let tree = document::blocks(&self.doc);
        for (section, page) in sections.iter().zip(&wanted) {
            let attrs = section
                .opened_by
                .and_then(|id| document::node_of(&tree, &id))
                .and_then(|node| document::attrs_at(&node));
            let Some(attrs) = attrs else { continue };
            // The page asked for is the one checked above, whatever the part
            // before reads now.
            let edit = SectionEdit::Page(edit);
            if let Err(e) = document::section::write_section(&attrs, edit, *page) {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }
}

/// The tests of the section commands: the merges, the undo and the places a
/// break may not stand.
#[cfg(test)]
#[path = "sections_tests.rs"]
mod tests;
