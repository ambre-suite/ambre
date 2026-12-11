//! The parts beside the body: notes, comments and their flattening into
//! blocks.

use std::collections::BTreeMap;

use crate::construct::WordConstruct;
use crate::model::{
    Block, Comment, CommentMarker, CommentState, Note, NoteKind, Paragraph, WordId,
};
use crate::opc::{self, Package, PartName};
use crate::read::package::{PartContext, parse_part};
use crate::read::state::Reader;
use crate::read::values::decimal_id;
use crate::report::Outcome;
use crate::xml::{Element, Ns};
use crate::{DocxError, rel, time};

impl Reader {
    pub(super) fn note_macros(&mut self, package: &mut Package<'_>) -> Result<(), DocxError> {
        let named = package.part_names().iter().any(|name| {
            name.as_str()
                .to_ascii_lowercase()
                .ends_with("vbaproject.bin")
        });
        let related = package
            .relationships(&opc::root())?
            .iter()
            .any(|rel| rel.is(rel::VBA_PROJECT));
        if named || related {
            self.report.record(WordConstruct::Macro, Outcome::Dropped);
        }
        Ok(())
    }

    /// The blocks of a header or a footer part.
    pub(super) fn part_blocks(
        &mut self,
        package: &mut Package<'_>,
        part: &PartName,
    ) -> Result<Vec<Block>, DocxError> {
        let rels = package.relationships(part)?;
        let root = parse_part(package, part)?;
        let context = PartContext::new(&rels);
        self.fields.clear();
        self.blocks(package, &context, &root)
    }

    pub(super) fn notes(
        &mut self,
        package: &mut Package<'_>,
        part: &PartName,
        kind: NoteKind,
    ) -> Result<Vec<Note>, DocxError> {
        let rels = package.relationships(part)?;
        let root = parse_part(package, part)?;
        let context = PartContext::new(&rels);
        let mut notes = Vec::new();
        for note in root.elements() {
            if !matches!(note.name(), "footnote" | "endnote") {
                continue;
            }
            // A separator note draws the rule above the notes, and no call
            // names it.
            if note.w_attr("type").is_some_and(|kind| kind != "normal") {
                continue;
            }
            let Some(id) = note.w_attr("id").and_then(decimal_id) else {
                continue;
            };
            self.fields.clear();
            let blocks = self.blocks(package, &context, note)?;
            self.report.record(
                match kind {
                    NoteKind::Footnote => WordConstruct::Footnote,
                    NoteKind::Endnote => WordConstruct::Endnote,
                },
                Outcome::Carried,
            );
            notes.push(Note {
                id: WordId::new(id),
                blocks,
            });
        }
        Ok(notes)
    }

    pub(super) fn comments(
        &mut self,
        package: &mut Package<'_>,
        part: &PartName,
        extended: Option<&Element>,
    ) -> Result<Vec<Comment>, DocxError> {
        // Word 2013 keeps a reply's parent and a thread's state apart, keyed
        // by the paragraph id of each comment's last paragraph.
        let mut by_paragraph: BTreeMap<String, (Option<String>, CommentState)> = BTreeMap::new();
        for entry in extended.into_iter().flat_map(Element::elements) {
            if !entry.is(Ns::W15, "commentEx") {
                continue;
            }
            let Some(paragraph) = entry.attr(Ns::W15, "paraId") else {
                continue;
            };
            let state = match entry.attr(Ns::W15, "done") {
                Some("1" | "true") => CommentState::Resolved,
                _ => CommentState::Open,
            };
            let parent = entry.attr(Ns::W15, "paraIdParent").map(str::to_owned);
            by_paragraph.insert(paragraph.to_owned(), (parent, state));
        }

        let rels = package.relationships(part)?;
        let root = parse_part(package, part)?;
        let context = PartContext::new(&rels);
        let mut comments = Vec::new();
        let mut last_paragraph: BTreeMap<String, WordId<CommentMarker>> = BTreeMap::new();
        let mut parents: Vec<Option<String>> = Vec::new();
        for comment in root.elements().filter(|e| e.is(Ns::W, "comment")) {
            let Some(id) = comment.w_attr("id").and_then(decimal_id) else {
                continue;
            };
            let id = WordId::new(id);
            self.fields.clear();
            let blocks = self.blocks(package, &context, comment)?;
            let paragraphs = self.flatten(blocks);
            let paragraph_id = comment
                .elements()
                .filter(|e| e.is(Ns::W, "p"))
                .last()
                .and_then(|p| p.attr(Ns::W14, "paraId"))
                .map(str::to_owned);
            let (parent, state) = paragraph_id
                .as_ref()
                .and_then(|key| by_paragraph.get(key).cloned())
                .unwrap_or_default();
            if let Some(key) = paragraph_id {
                last_paragraph.insert(key, id);
            }
            parents.push(parent);
            self.report.record(WordConstruct::Comment, Outcome::Carried);
            comments.push(Comment {
                id,
                author: comment.w_attr("author").unwrap_or_default().to_owned(),
                date: time::word_date(comment.w_attr("date"), comment.attr(Ns::W16du, "dateUtc")),
                paragraphs,
                parent: None,
                state,
            });
        }
        for (comment, parent) in comments.iter_mut().zip(parents) {
            comment.parent = parent.and_then(|key| last_paragraph.get(&key).copied());
        }
        Ok(comments)
    }

    /// The paragraphs of `blocks`, a table's read cell by cell. A comment
    /// holds paragraphs alone.
    fn flatten(&mut self, blocks: Vec<Block>) -> Vec<Paragraph> {
        let mut out = Vec::new();
        let mut stack: Vec<Block> = blocks.into_iter().rev().collect();
        while let Some(block) = stack.pop() {
            match block {
                Block::Paragraph(paragraph) => out.push(paragraph),
                Block::Table(table) => {
                    self.report
                        .record(WordConstruct::Table, Outcome::Approximated);
                    let cells = table
                        .rows
                        .into_iter()
                        .flat_map(|row| row.cells)
                        .flat_map(|cell| cell.blocks);
                    let mut inner: Vec<Block> = cells.collect();
                    inner.reverse();
                    stack.extend(inner);
                }
            }
        }
        out
    }
}
