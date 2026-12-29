//! The two footnote commands (`features/ambre-spec-prose-footnotes.md`).
//!
//! A note is an entry of `annots` naming the block that holds its text. A
//! call is one carrier character marked with the entry's identity. The identity is minted once, by
//! the peer that inserts the note (`PROSE-FEAT-096`, `PROSE-087`).

use crate::message::DocChar;
use ambre_core::id::{Footnote, Id};
use ambre_core::index::Pos;
use loro::{LoroMap, LoroText, TreeID};

use crate::logic::document;
use crate::logic::document::mark::MarkRoot;
use crate::logic::document::note;
use crate::logic::outcome::{ProseOutcome, block_id};
use crate::message::{BlockType, ProseEvent, ProseRefusal};

use super::ProseState;
use ambre_core::crdt::CrdtName as _;

/// An anchor the engine mints into a carrier character: a footnote call or a
/// cross reference.
pub(super) enum OwnedAnchor<'a> {
    Footnote(&'a Id<Footnote>),
    CrossRef(&'a crate::logic::document::xref::CrossRefMark),
}

impl OwnedAnchor<'_> {
    /// The root the anchor's mark is stored under.
    fn root(&self) -> MarkRoot {
        match self {
            Self::Footnote(_) => MarkRoot::Footnote,
            Self::CrossRef(_) => MarkRoot::CrossRef,
        }
    }

    /// The value the mark stores, which the anchor readers parse back.
    fn stored(&self) -> String {
        match self {
            Self::Footnote(id) => id.to_hyphenated(),
            Self::CrossRef(record) => record.as_str().to_owned(),
        }
    }
}

impl ProseState {
    /// A note holding `text`, and one call to it at `pos` in `block`
    /// (`PROSE-FEAT-099`).
    ///
    /// The note's text goes to its entry and never into the block
    /// (`PROSE-FEAT-100`). A header or a footer is refused, since a band drawn
    /// on every page cannot own one page's note (`PROSE-FEAT-071`).
    pub(super) fn insert_footnote(
        &mut self,
        block: &TreeID,
        pos: Pos<DocChar>,
        text: &str,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if document::is_band(&tree, block) {
            return ProseOutcome::refused(ProseRefusal::FootnoteInBand);
        }
        if document::is_note(&tree, block) {
            return ProseOutcome::refused(ProseRefusal::FootnoteInNote);
        }
        let Some(body) = self.body_of(block) else {
            return Self::err_no_block(block);
        };
        let at = pos;
        if at.to_usize() > body.len_unicode() {
            return Self::err_bad_range();
        }
        let id = self.ids.mint();
        let note = match self.write_note(&id, text) {
            Ok(note) => note,
            Err(e) => return Self::err_write(e),
        };
        if let Err(e) = Self::write_carrier(&body, at, &OwnedAnchor::Footnote(&id)) {
            return Self::err_write(e);
        }
        // The user writes the note next (`PROSE-FEAT-499`).
        let mut outcome = self.commit_notes();
        outcome.display.push(ProseEvent::CaretPlaced {
            block: block_id(note),
            offset: Pos::<DocChar>::from_usize(
                document::get_block_text(&self.doc, &note).len_unicode(),
            ),
        });
        outcome
    }

    /// Remove note `id` and every call still carrying it (`PROSE-FEAT-070`).
    ///
    /// Only the call characters leave the text they sat in
    /// (`PROSE-FEAT-101`). The calls are removed from the last one back, so an
    /// earlier offset still names its character.
    pub(super) fn delete_footnote(&mut self, id: &Id<Footnote>) -> ProseOutcome {
        if note::entry(&self.doc, &self.roots, id).is_none() {
            return ProseOutcome::refused(ProseRefusal::NoSuchFootnote(*id));
        }
        let calls: Vec<document::Anchor<Id<Footnote>>> =
            note::footnote_calls(&self.doc, &self.roots)
                .into_iter()
                .filter(|anchor| anchor.value == *id)
                .collect();
        for call in calls.iter().rev() {
            let body = document::get_block_text(&self.doc, &call.block);
            if let Err(e) = body.delete(call.offset.to_usize(), 1) {
                return Self::err_write(e);
            }
        }
        if let Some(block) = note::block(&self.doc, &self.roots, id)
            // Hidden, not removed: an undo raises no removed node (`PROSE-118`).
            && let Err(e) =
                document::hide_block(&self.doc, &document::blocks(&self.doc), &block)
        {
            return Self::err_write(e);
        }
        if let Err(e) = document::annots(&self.doc).delete(&id.to_hyphenated()) {
            return Self::err_write(e);
        }
        self.commit_notes()
    }

    /// Every note, numbered or orphaned, as the view lists it.
    #[must_use]
    pub fn footnotes(&self) -> Vec<crate::message::FootnoteEntry> {
        note::entries(&self.doc, &self.roots)
    }

    /// The entry of a new note, and the block holding its text, which it
    /// answers. That block is a root paragraph marked as a note, so the body
    /// flow never meets it (`PROSE-FEAT-305`).
    pub(in crate::logic) fn write_note(
        &self,
        id: &Id<Footnote>,
        text: &str,
    ) -> Result<TreeID, document::WriteError> {
        let block = write_note_block(&self.doc, text)?;
        super::spacing::write_tight(&self.doc, &block, self.tight_space())?;
        let annots = document::annots(&self.doc);
        let entry = annots
            .insert_container(&id.to_hyphenated(), LoroMap::new())
            .map(document::Fields::<document::AnnotKey>::new)?;
        entry.insert(
            document::AnnotKey::Kind,
            document::AnnotKind::Footnote.as_str(),
        )?;
        entry.insert(document::AnnotKey::NoteBlock, block.to_string())?;
        Ok(block)
    }

    /// One carrier character at `at`, marked with `anchor` under its root.
    /// The mark never expands, so typing beside it stays plain text.
    pub(super) fn write_carrier(
        body: &LoroText,
        at: Pos<DocChar>,
        anchor: &OwnedAnchor<'_>,
    ) -> Result<(), document::WriteError> {
        let at = at.to_usize();
        let mut buffer = [0_u8; 4];
        body.insert(at, document::CARRIER.encode_utf8(&mut buffer))?;
        body.mark(at..at + 1, anchor.root().as_str(), anchor.stored())
            .map_err(document::WriteError::from)
    }

    /// Commit a footnote command and answer the list it leaves.
    fn commit_notes(&mut self) -> ProseOutcome {
        self.commit_then(|state| ProseEvent::FootnotesUpdated {
            notes: note::entries(&state.doc, &state.roots),
        })
    }
}

/// A root paragraph marked as a note, holding `text`.
fn write_note_block(document: &loro::LoroDoc, text: &str) -> Result<TreeID, document::WriteError> {
    let block = document::create_block(document, None, BlockType::Paragraph).ok_or(
        document::WriteError::Refused(document::RefusalCause::TreeRefusedNoteBlock),
    )?;
    let tree = document::blocks(document);
    document::node_of(&tree, &block)
        .ok_or(document::WriteError::Refused(
            document::RefusalCause::NoteBlockMissing,
        ))?
        .insert(document::NodeKey::Note, true)?;
    document::get_block_text(document, &block).insert(0, text)?;
    Ok(block)
}

/// The unit tests of the `notes` module.
#[cfg(test)]
#[path = "notes_tests.rs"]
mod tests;
