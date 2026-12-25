//! The copy and paste commands. A copy walks the selection, and a paste
//! writes the text, the own bytes or the HTML blocks back in one commit
//! (`features/ambre-spec-prose-clipboard.md`).

use super::blocks::{clip_run, init, len_of, marked};
use super::html_write;
use super::payload::{MAGIC, Payload, own_payload};
use super::picture::own_picture;
use crate::logic::ProseState;
use crate::logic::document::{self, StoredLevel};
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::logic::text::{marked_runs, write_runs};
use crate::message::{BlockId, ProseEvent};
use crate::message::{BlockType, DocChar, HeadingLevel, ListStyle};
use ambre_core::index::{Len, Pos, Span};
use ambre_prose_form::clip::{ClipBlock, ClipItem, ClipKind, ClipRun};
use loro::{TreeID, TreeParentId};

impl ProseState {
    /// The kind a block pastes back as.
    fn clip_kind(&self, id: &TreeID) -> ClipKind {
        let tree = document::blocks(&self.doc);
        match document::block_type_of(&tree, id) {
            Some(BlockType::Heading) => ClipKind::Heading(
                document::heading_level_of(&tree, id)
                    .map_or(HeadingLevel::H1, StoredLevel::clamped),
            ),
            Some(BlockType::ListItem) => match document::list_style_of(&tree, id) {
                Some(ListStyle::Ordered(style)) => ClipKind::Ordered(style),
                Some(ListStyle::Todo(done)) => ClipKind::Todo(done),
                _ => ClipKind::Bullet,
            },
            Some(BlockType::CodeBlock) => ClipKind::Code(self.code_lang_of(&block_id(*id))),
            _ => ClipKind::Paragraph,
        }
    }

    /// The payload of a whole selection, whatever the view shows of it
    /// (`PROSE-UI-040`). It writes nothing (`PROSE-UI-109`).
    pub(in crate::logic) fn copy_range(
        &self,
        ticket: ambre_bus::CopyTicket,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> ProseOutcome {
        let mut blocks = Vec::new();
        let mut text = String::new();
        for (block, span) in self.selected_spans(anchor, focus) {
            let id = tree_id(block);
            let Some(body) = self.body_of(&id) else {
                continue;
            };
            let runs: Vec<ClipRun> = marked_runs(&body, span).into_iter().map(clip_run).collect();
            if !blocks.is_empty() {
                text.push('\n');
            }
            text.extend(runs.iter().map(|run| run.text.as_str()));
            blocks.push(ClipBlock {
                kind: self.clip_kind(&id),
                runs,
            });
        }
        let mut outcome = ProseOutcome::nothing();
        let html = html_write::write(&blocks);
        let payload = Payload {
            magic: MAGIC,
            blocks,
        };
        match postcard::to_allocvec(&payload) {
            Ok(payload) => outcome.display.push(ProseEvent::Clipboard {
                ticket,
                text,
                html,
                payload: ambre_core::Payload::<ambre_core::ClipboardBytes>::new(payload),
            }),
            Err(e) => tracing::warn!("Prose: a copy could not be encoded: {e}"),
        }
        outcome
    }

    /// Write plain text of several lines at `at`, one paragraph per line,
    /// the way a rich payload of paragraphs lands (`PROSE-UI-042`).
    fn paste_text(&mut self, at: (TreeID, Pos<DocChar>), text: &str) -> ProseOutcome {
        let blocks = text
            .split('\n')
            .map(|line| ClipBlock {
                kind: ClipKind::Paragraph,
                runs: vec![ClipRun {
                    text: line
                        .chars()
                        .filter(|&c| crate::logic::document::body_keeps(c))
                        .collect(),
                    marks: Vec::new(),
                }],
            })
            .collect();
        self.paste_blocks(
            at,
            Payload {
                magic: MAGIC,
                blocks,
            },
        )
    }

    /// Write a payload this application copied at `at`, in one commit. The
    /// first block's text joins the paragraph at `at`, and the others land as
    /// blocks of their own kind. The last one takes the text that followed
    /// `at` (`PROSE-UI-107`). Nothing outside that paragraph changes
    /// (`PROSE-UI-112`). The caret lands after what was pasted.
    ///
    /// The richest half the clipboard held wins: this application's bytes,
    /// then HTML, then the plain text. Bytes another application wrote do not
    /// decode, and HTML with no text in it reads as no block. Each then falls
    /// through to the next half. The markup module reads the HTML half into
    /// `html`: the blocks a copy writes, and the tables between them. Each
    /// of their marks is checked here again. A paste whose module could not
    /// load holds no item, and falls through to the text.
    ///
    /// A table lands as a table where the caret's block may sit beside one
    /// (`PROSE-UI-225`). Inside a cell, a list, a band or a note it lands as
    /// one block or more per cell, as it read before tables landed.
    pub(in crate::logic) fn paste(
        &mut self,
        at: (TreeID, Pos<DocChar>),
        text: &str,
        html: Vec<ClipItem>,
        bytes: Option<&ambre_core::Payload<ambre_core::ClipboardBytes>>,
    ) -> ProseOutcome {
        if let Some(payload) = own_payload(bytes) {
            return self.paste_blocks(at, payload);
        }
        if let Some(payload) = own_picture(bytes) {
            return self.paste_picture(at, None, payload);
        }
        // A table lands beside the caret's block when its parent takes one,
        // and the block sits in no band or note.
        let tree = document::blocks(&self.doc);
        let parent = match tree.parent(at.0) {
            Some(TreeParentId::Node(parent)) => Some(parent),
            _ => None,
        };
        let tables = html.iter().any(|item| matches!(item, ClipItem::Table(_)))
            && !document::is_aside(&tree, &at.0)
            && document::nesting_allows(&tree, parent, BlockType::Table);
        if tables {
            return self.paste_items(at, html);
        }
        if !html.is_empty() {
            return self.paste_blocks(
                at,
                Payload {
                    magic: MAGIC,
                    blocks: html.into_iter().flat_map(ClipItem::flattened).collect(),
                },
            );
        }
        self.paste_text(at, text)
    }

    /// Take the selection from `anchor` to `focus` out, then paste where it
    /// collapsed, as one undo item (`CHROME-184`). The ends arrive in either
    /// order.
    ///
    /// A paste that writes nothing takes the deletion back, so the selection
    /// text stands as it did, and the history keeps no step of it.
    pub(in crate::logic) fn paste_over(
        &mut self,
        anchor: (TreeID, Pos<DocChar>),
        focus: (TreeID, Pos<DocChar>),
        text: &str,
        html: Vec<ClipItem>,
        bytes: Option<&ambre_core::Payload<ambre_core::ClipboardBytes>>,
    ) -> ProseOutcome {
        if let Some(payload) = own_picture(bytes) {
            return self.paste_picture(anchor, Some(focus), payload);
        }
        self.replace(anchor, focus, |state, at| {
            state.paste(at, text, html, bytes)
        })
    }

    /// Take the text from `anchor` to `focus` out, then `write` where it
    /// collapsed, as one undo item.
    pub(super) fn replace(
        &mut self,
        anchor: (TreeID, Pos<DocChar>),
        focus: (TreeID, Pos<DocChar>),
        write: impl FnOnce(&mut Self, (TreeID, Pos<DocChar>)) -> ProseOutcome,
    ) -> ProseOutcome {
        // The deletion and the paste each commit, and the hold makes the two
        // commits one step. The steps before it stay aside, so a refusal
        // gives both sides of the history back (`UNDO-021`).
        self.history.hold();
        let outcome = match self.take_range(anchor, focus) {
            Ok(at) => {
                self.doc.commit();
                write(self, at)
            }
            Err(refused) => refused,
        };
        if outcome.update.is_some() {
            self.history.release();
            return outcome;
        }
        // A write left pending joins the held step, so the inverse takes it
        // back with the deletion.
        self.doc.commit();
        let _ = self.history.withdraw(&self.doc);
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Recorded.as_str());
        self.doc.commit();
        self.history.restore();
        // The deletion and its inverse are operations of the log all the
        // same: they leave as a delta, and the view hears of the text.
        let mut flushed = self.commit_with(Vec::new());
        flushed.display.extend(outcome.display);
        flushed
    }

    fn paste_blocks(&mut self, at: (TreeID, Pos<DocChar>), payload: Payload) -> ProseOutcome {
        let Some(body) = self.body_of(&at.0) else {
            return Self::err_no_block(&at.0);
        };
        let pos = at.1;
        let len = Len::<DocChar>::of(body.len_unicode()).as_end();
        if pos > len {
            return Self::err_bad_range();
        }
        let Some((first, rest)) = payload.blocks.split_first() else {
            return ProseOutcome::nothing();
        };
        if len == Pos::<DocChar>::ZERO
            && let Err(refused) = self.adopt(&at.0, first)
        {
            return refused;
        }
        let Some((last, middle)) = rest.split_last() else {
            if let Err(e) = write_runs(&body, pos, &marked(first)) {
                return Self::err_write(e);
            }
            return self.commit_with(vec![ProseEvent::CaretPlaced {
                block: block_id(at.0),
                offset: at.1 + len_of(first),
            }]);
        };
        // A band or a note is one block: a paste of several has nowhere to go.
        if document::is_aside(&document::blocks(&self.doc), &at.0) {
            return Self::err_nesting();
        }
        let tail = marked_runs(&body, Span::<DocChar>::new(pos, len));
        if pos < len
            && let Err(e) = body.delete(pos.to_usize(), len.len_from(pos).to_usize())
        {
            return Self::err_write(e);
        }
        if let Err(e) = write_runs(&body, pos, &marked(first)) {
            return Self::err_write(e);
        }
        let mut previous = at.0;
        for block in middle.iter().chain([last]) {
            let init = init(&block.kind);
            let id = match self.mint_placed(None, Some(previous), init.block_type()) {
                Ok(id) => id,
                Err(refused) => return refused,
            };
            if let Err(e) = self.write_init(&id, &init) {
                return Self::err_write(e);
            }
            let text = document::get_block_text(&self.doc, &id);
            if let Err(e) = write_runs(&text, Pos::<DocChar>::ZERO, &marked(block)) {
                return Self::err_write(e);
            }
            previous = id;
        }
        let text = document::get_block_text(&self.doc, &previous);
        let offset = len_of(last).as_end();
        if let Err(e) = write_runs(&text, offset, &tail) {
            return Self::err_write(e);
        }
        self.commit_with(vec![ProseEvent::CaretPlaced {
            block: block_id(previous),
            offset,
        }])
    }

    /// Give an empty paragraph the type of the first pasted block.
    ///
    /// Word and Google Docs do the same: a heading pasted on an empty line
    /// lands as a heading. A typed target, or one whose parent refuses the
    /// type, keeps its own.
    pub(super) fn adopt(&mut self, id: &TreeID, first: &ClipBlock) -> Result<(), ProseOutcome> {
        let tree = document::blocks(&self.doc);
        let init = init(&first.kind);
        let kind = init.block_type();
        if kind == BlockType::Paragraph
            || document::block_type_of(&tree, id) != Some(BlockType::Paragraph)
        {
            return Ok(());
        }
        let parent = match tree.parent(*id) {
            Some(TreeParentId::Node(parent)) => Some(parent),
            Some(TreeParentId::Root) => None,
            _ => return Ok(()),
        };
        if !document::nesting_allows(&tree, parent, kind) {
            return Ok(());
        }
        let Some(node) = document::node_of(&tree, id) else {
            return Err(Self::err_no_block(id));
        };
        if let Err(e) = node.insert(document::NodeKey::Type, i64::from(kind.code())) {
            return Err(Self::err_write(e));
        }
        self.write_init(id, &init).map_err(Self::err_write)
    }
}
