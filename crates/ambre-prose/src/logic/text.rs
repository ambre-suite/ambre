//! Typing, deleting, the cross-paragraph join and the split
//! (`features/ambre-spec-prose-text-editing.md`).
//!
//! Every offset here is a count of Unicode code points into the body of the
//! block the command names (`PROSE-045`). That is the unit Loro indexes a text
//! container with.
//!
//! **The join is the deletion.** A deletion across paragraphs keeps the head
//! block (`PROSE-041`), appends the tail's surviving suffix to it
//! (`PROSE-037`), and removes what it emptied (`PROSE-101`). Backspace at
//! offset zero is that deletion with both endpoints at the boundary. A merge
//! and a cross-paragraph delete are therefore one code path and one convergence
//! case (`PROSE-039`).

use crate::message::HeldMarks;
use crate::message::{DocChar, MarkKey};
use ambre_core::StepDirection;
use ambre_core::index::{Len, Pos, Span};
use loro::{LoroText, TreeID, TreeParentId};

use crate::logic::document;
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::message::{BlockId, BlockType, ProseEvent, StyleId};

use super::ProseState;

/// A place in the text of one block.
type Edge = (TreeID, Pos<DocChar>);

impl ProseState {
    /// The live blocks in the order a reader meets them: a prefix walk of the
    /// tree.
    ///
    /// A selection's two endpoints arrive in either order, and this is what
    /// tells the head from the tail.
    pub(super) fn document_order(&self) -> Vec<TreeID> {
        document::flow(&document::blocks(&self.doc))
    }

    /// The body text of a live block that carries one.
    pub(super) fn body_of(&self, id: &TreeID) -> Option<LoroText> {
        let tree = document::blocks(&self.doc);
        document::block_type_of(&tree, id)
            .filter(|t| t.has_body())
            .map(|_| document::get_block_text(&self.doc, id))
    }

    /// The text a live block carries, for a test and for the view's own reads.
    #[must_use]
    pub fn text_of(&self, id: &BlockId) -> Option<String> {
        self.body_of(&tree_id(*id)).map(|text| text.to_string())
    }

    /// The live root blocks, in document order.
    #[must_use]
    pub fn root_blocks(&self) -> Vec<BlockId> {
        document::roots(&document::blocks(&self.doc))
            .into_iter()
            .map(block_id)
            .collect()
    }

    // -- the four editing commands -----------------------------------------

    /// Insert one committed run of text at one position in one block, with the
    /// marks pressed at the caret (`PROSE-FEAT-522`).
    pub(super) fn insert_text(
        &mut self,
        id: &TreeID,
        pos: Pos<DocChar>,
        text: &str,
        held: HeldMarks,
    ) -> ProseOutcome {
        let Some(body) = self.body_of(id) else {
            return Self::err_no_block(id);
        };
        if pos > Len::<DocChar>::of(body.len_unicode()).as_end() {
            return Self::err_bad_range();
        }
        if text.is_empty() {
            // Nothing to write, so nothing to broadcast (`PROSE-047`).
            return ProseOutcome::nothing();
        }
        if let Err(e) = body.insert(pos.to_usize(), text) {
            return Self::err_write(e);
        }
        let typed = Span::<DocChar>::from_len(pos, ambre_core::char_len(text).as_axis::<DocChar>());
        // Plain text typed inside a suggestion is no part of it
        // (`PROSE-FEAT-307`).
        if let Err(e) = crate::logic::document::suggest::strip_inherited(&body, typed) {
            return Self::err_write(e);
        }
        if let Err(refused) = self.write_held(id, typed, held) {
            return refused;
        }
        self.commit_with(Vec::new())
    }

    /// Delete a range inside one block.
    pub(super) fn delete_text(&mut self, id: &TreeID, range: Span<DocChar>) -> ProseOutcome {
        if let Err(refused) = self.take_text(id, range) {
            return refused;
        }
        if normalize(range).is_empty() {
            return ProseOutcome::nothing();
        }
        self.commit_with(Vec::new())
    }

    /// Delete one arbitrary, possibly cross-block, selection.
    ///
    /// The endpoints arrive in either order and this normalizes them against
    /// the document order. It is the one primitive of the four editing paths.
    pub(super) fn delete_range(
        &mut self,
        anchor: (TreeID, Pos<DocChar>),
        focus: (TreeID, Pos<DocChar>),
    ) -> ProseOutcome {
        if anchor.0 == focus.0 {
            return self.delete_text(&anchor.0, Span::<DocChar>::new(anchor.1, focus.1));
        }
        if let Err(refused) = self.take_range(anchor, focus) {
            return refused;
        }
        self.commit_with(Vec::new())
    }

    /// Join `id` with the block that touches it on `side`, for a caret at
    /// `pos`. It is the deletion of an empty range (`PROSE-039`).
    ///
    /// An empty paragraph beside a table is deleted alone (`PROSE-196`).
    ///
    /// The block beside it is read here, whatever the view held. A table, a
    /// picture, a break or the edge of a cell may stand there. Nothing is
    /// written then, and the caret goes back to `pos` (`PROSE-190`).
    pub(super) fn join_block(
        &mut self,
        id: TreeID,
        pos: Pos<DocChar>,
        side: StepDirection,
    ) -> ProseOutcome {
        if self.leaves_a_table(id, side) {
            return self.delete_block(&id);
        }
        let Some((from, to)) = self.joined_edges(id, pos, side) else {
            return ProseOutcome {
                display: vec![ProseEvent::CaretPlaced {
                    block: block_id(id),
                    offset: pos,
                }],
                ..ProseOutcome::nothing()
            };
        };
        match self.take_range(from, to) {
            Ok((block, offset)) => self.commit_with(vec![ProseEvent::CaretPlaced {
                block: block_id(block),
                offset,
            }]),
            Err(refused) => refused,
        }
    }

    /// Whether `id` is an empty paragraph between a table on `side` and a text
    /// on its other side. It alone goes, and a place to write stays
    /// (`PROSE-196`).
    fn leaves_a_table(&self, id: TreeID, side: StepDirection) -> bool {
        let order = self.document_order();
        let Some(at) = order.iter().position(|block| *block == id) else {
            return false;
        };
        let before = at.checked_sub(1).and_then(|at| order.get(at));
        let (Some(before), Some(after)) = (before, order.get(at + 1)) else {
            return false;
        };
        let (table, text) = match side {
            StepDirection::Forward => (after, before),
            StepDirection::Backward => (before, after),
        };
        let tree = document::blocks(&self.doc);
        let in_table = |id: &TreeID| Self::nearest(&tree, id, BlockType::Table).is_some();
        self.body_of(&id).is_some_and(|body| body.is_empty())
            && document::children_of(&tree, Some(id)).is_empty()
            && !in_table(&id)
            && in_table(table)
            && self.body_of(text).is_some()
            && !in_table(text)
    }

    /// The end of one block and the start of the next one, around the edge a
    /// caret at `pos` of `id` stands at. `None` when there is nothing to join.
    fn joined_edges(
        &self,
        id: TreeID,
        pos: Pos<DocChar>,
        side: StepDirection,
    ) -> Option<(Edge, Edge)> {
        let end_of =
            |id: &TreeID| Some(Len::<DocChar>::of(self.body_of(id)?.len_unicode()).as_end());
        let edge = match side {
            StepDirection::Forward => end_of(&id)?,
            StepDirection::Backward => Pos::<DocChar>::ZERO,
        };
        if pos != edge {
            return None;
        }
        let order = self.document_order();
        let at = order.iter().position(|block| *block == id)?;
        let beside = match side {
            StepDirection::Forward => *order.get(at + 1)?,
            StepDirection::Backward => *order.get(at.checked_sub(1)?)?,
        };
        let end = end_of(&beside)?;
        let tree = document::blocks(&self.doc);
        let cell_of = |id: &TreeID| Self::nearest(&tree, id, BlockType::TableCell);
        if cell_of(&beside) != cell_of(&id) {
            return None;
        }
        Some(match side {
            StepDirection::Forward => ((id, pos), (beside, Pos::<DocChar>::ZERO)),
            StepDirection::Backward => ((beside, end), (id, pos)),
        })
    }

    /// [`Self::delete_text`], uncommitted. Answers where the deletion
    /// collapsed: the start of the range, widened to a whole cluster. An
    /// empty range writes nothing.
    fn take_text(
        &mut self,
        id: &TreeID,
        range: Span<DocChar>,
    ) -> Result<(TreeID, Pos<DocChar>), ProseOutcome> {
        let Some(body) = self.body_of(id) else {
            return Err(Self::err_no_block(id));
        };
        let range = normalize(range);
        if range.end > Len::<DocChar>::of(body.len_unicode()).as_end() {
            return Err(Self::err_bad_range());
        }
        if range.is_empty() {
            return Ok((*id, range.start));
        }
        // The view reads its clusters on a layout that may be older than the
        // body, so the range is widened against the body itself (`PROSE-124`).
        let range = whole_graphemes(&body.to_string(), range);
        body.delete(range.start.to_usize(), range.len().to_usize())
            .map_err(Self::err_write)?;
        Ok((*id, range.start))
    }

    /// [`Self::delete_range`], uncommitted. Answers where the deletion
    /// collapsed: the head block, at the start of the range. An end that names
    /// a block of no text covers it whole (`PROSE-UI-544`).
    pub(super) fn take_range(
        &mut self,
        anchor: (TreeID, Pos<DocChar>),
        focus: (TreeID, Pos<DocChar>),
    ) -> Result<(TreeID, Pos<DocChar>), ProseOutcome> {
        if anchor.0 == focus.0 {
            return self.take_text(&anchor.0, Span::<DocChar>::new(anchor.1, focus.1));
        }
        let order = self.document_order();
        let anchor_at = order.iter().position(|id| *id == anchor.0);
        let focus_at = order.iter().position(|id| *id == focus.0);
        let (Some(anchor_at), Some(focus_at)) = (anchor_at, focus_at) else {
            return Err(Self::err_no_block(if anchor_at.is_none() {
                &anchor.0
            } else {
                &focus.0
            }));
        };
        let (start, end) = if anchor_at <= focus_at {
            (anchor, focus)
        } else {
            (focus, anchor)
        };
        let covered = order
            .get(anchor_at.min(focus_at)..=anchor_at.max(focus_at))
            .unwrap_or_default();
        let mut texts = covered
            .iter()
            .filter_map(|id| Some((*id, self.body_of(id)?)));
        let Some((head, head_body)) = texts.next() else {
            return Err(Self::err_no_block(&start.0));
        };
        let (tail, tail_body) = texts
            .next_back()
            .unwrap_or_else(|| (head, head_body.clone()));
        let head_len = Len::<DocChar>::of(head_body.len_unicode()).as_end();
        let tail_len = Len::<DocChar>::of(tail_body.len_unicode()).as_end();
        let head_off = if head == start.0 {
            start.1
        } else {
            Pos::<DocChar>::ZERO
        };
        let tail_off = if tail == end.0 { end.1 } else { tail_len };
        if head_off > head_len || tail_off > tail_len {
            return Err(Self::err_bad_range());
        }
        // Neither endpoint cuts a cluster in two (`PROSE-124`).
        let head_off = whole_graphemes(
            &head_body.to_string(),
            Span::<DocChar>::new(head_off, head_off),
        )
        .start;
        let tail_off = whole_graphemes(
            &tail_body.to_string(),
            Span::<DocChar>::new(tail_off, tail_off),
        )
        .end;
        // What survives of the last paragraph, before anything is written
        // (`PROSE-037`), with the marks it carries (`PROSE-042`).
        // The edge of a cell is no paragraph boundary: what survives there
        // stays on its side of it (`PROSE-FEAT-490`).
        let tree = document::blocks(&self.doc);
        let cell_of = |id: &TreeID| Self::nearest(&tree, id, BlockType::TableCell);
        let joins = cell_of(&head) == cell_of(&tail);
        let surviving = marked_runs(&tail_body, Span::<DocChar>::new(tail_off, tail_len));
        head_body
            .delete(head_off.to_usize(), head_len.len_from(head_off).to_usize())
            .map_err(Self::err_write)?;
        if joins {
            write_runs(&head_body, head_off, &surviving).map_err(Self::err_write)?;
        } else {
            tail_body
                .delete(0, tail_off.to_usize())
                .map_err(Self::err_write)?;
        }
        let stays = (!joins && tail_off < tail_len).then_some(tail);
        // Every block the deletion emptied goes (`PROSE-101`). The head is the
        // exception the frame condition names: it keeps its identity and its
        // paragraph style whether or not it is left empty (`PROSE-041`). An
        // ancestor of either endpoint stays too, or the deletion would take the
        // head out of the tree with it.
        //
        // A picture between the endpoints goes too: the selection covers it
        // whole (`PROSE-UI-530`).
        //
        // Two further blocks stay. Any other block that carries no body was
        // never emptied by a text deletion. A table the selection merely crossed is
        // structure, and dropping it takes rows the reader never selected.
        // Nor does a block whose subtree reaches past the selection go, because
        // deleting it would take the blocks beyond the focus with it.
        let beyond = order.get(anchor_at.max(focus_at) + 1..).unwrap_or_default();
        let emptied: Vec<TreeID> = covered
            .iter()
            .copied()
            .filter(|id| *id != head && Some(*id) != stays)
            .filter(|id| !document::is_ancestor_of(&tree, id, &head))
            .filter(|id| {
                document::block_type_of(&tree, id)
                    .is_some_and(|kind| kind.has_body() || kind == BlockType::Image)
            })
            .filter(|id| {
                !beyond
                    .iter()
                    .any(|later| document::is_ancestor_of(&tree, id, later))
            })
            .collect();
        let gone: ambre_core::hash::HashSet<TreeID> = emptied.iter().copied().collect();
        let mut kept: Option<TreeID> = None;
        for id in emptied {
            // A cell the deletion takes whole keeps its first paragraph, with
            // no text in it: a caret stands in nothing else.
            if let Some(cell) = cell_of(&id)
                && kept != Some(cell)
                && document::children_of(&tree, Some(cell))
                    .iter()
                    .all(|child| gone.contains(child))
                && let Some(body) = self.body_of(&id)
            {
                body.delete(0, body.len_unicode())
                    .map_err(Self::err_write)?;
                kept = Some(cell);
                continue;
            }
            if let Err(e) = document::hide_block(&self.doc, &tree, &id) {
                tracing::warn!("Prose: the tree refused to hide an emptied block: {e}");
            }
        }
        Ok((head, head_off))
    }

    /// Split a paragraph at the caret.
    ///
    /// The new paragraph carries the source's type and paragraph style
    /// (`PROSE-038`). At the end of a heading it opens a body paragraph
    /// instead, with the body style of a new document (`PROSE-148`).
    /// Word and Writer do so: a writer ends a heading to write under it. The text the two hold between them is unchanged, and the
    /// source keeps its identity (`PROSE-042`). The event names the new block,
    /// because the view cannot mint the id and needs it to place the caret
    /// (`PROSE-UI-141`).
    pub(super) fn split_block(&mut self, id: &TreeID, pos: Pos<DocChar>) -> ProseOutcome {
        let Some(body) = self.body_of(id) else {
            return Self::err_no_block(id);
        };
        // A band or a note is one block the metadata names. A split would
        // put its tail in the body flow.
        if document::is_aside(&document::blocks(&self.doc), id) {
            return Self::err_nesting();
        }
        let len = Len::<DocChar>::of(body.len_unicode()).as_end();
        if pos > len {
            return Self::err_bad_range();
        }
        let tail = marked_runs(&body, Span::<DocChar>::new(pos, len));
        let tree = document::blocks(&self.doc);
        let Some(block_type) = document::block_type_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        // Enter in an empty item ends the list, as Word and Google Docs do
        // (`PROSE-FEAT-551`, `PROSE-FEAT-552`).
        if block_type == BlockType::ListItem && len == Pos::<DocChar>::ZERO {
            return self.end_list(id);
        }
        let parent = match tree.parent(*id) {
            Some(TreeParentId::Node(parent)) => Some(parent),
            Some(TreeParentId::Root) => None,
            // A block whose parent is the deleted root, or none at all, is not
            // one a command reaches.
            _ => return Self::err_no_block(id),
        };
        // A split at the end of a block can open a paragraph of the next
        // style its style names. It then carries nothing else
        // (`PROSE-STYLE-072`). A list item keeps its marker and its style.
        let next = (pos == len && block_type != BlockType::ListItem)
            .then(|| self.next_style_of(id))
            .flatten();
        let body_after_heading = block_type == BlockType::Heading && pos == len;
        // A split on the empty last line of the code ends it. A paragraph
        // follows, and the empty line goes (`PROSE-FEAT-505`).
        let leaves_code = block_type == BlockType::CodeBlock
            && pos == len
            && body
                .to_string()
                .chars()
                .next_back()
                .is_none_or(|c| c == '\n');
        let new_type = if body_after_heading || leaves_code || next.is_some() {
            BlockType::Paragraph
        } else {
            block_type
        };
        let Some(new_block) = document::create_block(&self.doc, parent, new_type) else {
            return Self::err_write(document::WriteError::Refused(
                document::RefusalCause::TreeRefusedBlock,
            ));
        };
        if let Err(e) = tree.mov_after(new_block, *id) {
            return Self::err_write(e);
        }
        let styled = if let Some(next) = &next {
            self.write_next_style(&new_block, next)
        } else if body_after_heading || leaves_code {
            self.write_body_style(&new_block)
        } else {
            self.carry_style(id, &new_block)
        };
        if let Err(e) = styled {
            return Self::err_write(e);
        }
        if leaves_code
            && let Some(line) = len.to_usize().checked_sub(1)
            && let Err(e) = body.delete(line, 1)
        {
            return Self::err_write(e);
        }
        if pos < len {
            if let Err(e) = body.delete(pos.to_usize(), len.len_from(pos).to_usize()) {
                return Self::err_write(e);
            }
            let new_body = document::get_block_text(&self.doc, &new_block);
            if let Err(e) = write_runs(&new_body, Pos::<DocChar>::ZERO, &tail) {
                return Self::err_write(e);
            }
        }
        self.commit_with(vec![ProseEvent::BlockSplit {
            source: block_id(*id),
            new_block: block_id(new_block),
        }])
    }
}

impl ProseState {
    /// Name `next` on the new paragraph a split opens. The built-in body
    /// style is the paragraph's own, so the paragraph names none.
    fn write_next_style(
        &self,
        target: &TreeID,
        next: &StyleId,
    ) -> Result<(), document::WriteError> {
        if document::BuiltInStyle::of(next).is_some() {
            return Ok(());
        }
        let tree = document::blocks(&self.doc);
        let Some(node) = document::node_of(&tree, target) else {
            return Err(document::WriteError::Refused(
                document::RefusalCause::NewBlockVanished,
            ));
        };
        node.insert(document::NodeKey::Style, next.as_str())?;
        Ok(())
    }

    /// Write the body style of a new document on a new paragraph: the space
    /// after, and no first-line indent (`PROSE-UI-285`, `PROSE-UI-352`). A
    /// document whose Body gives a space needs none on the paragraph.
    fn write_body_style(&self, target: &TreeID) -> Result<(), document::WriteError> {
        if self.body_space().is_some() {
            return Ok(());
        }
        let tree = document::blocks(&self.doc);
        let Some(node) = document::node_of(&tree, target) else {
            return Err(document::WriteError::Refused(
                document::RefusalCause::NewBlockVanished,
            ));
        };
        node.insert(
            document::NodeKey::SpaceAfter,
            f64::from(super::spacing::NEW_SPACE_AFTER.get()),
        )?;
        Ok(())
    }
}

/// The span of every code point `body` holds.
pub(super) fn body_span(body: &LoroText) -> Span<DocChar> {
    Span::<DocChar>::from_len(Pos::<DocChar>::ZERO, Len::<DocChar>::of(body.len_unicode()))
}

/// One run of body text and the marks it carries. The text is content, so
/// `Debug` prints its length alone.
#[derive(Clone, PartialEq)]
pub(super) struct MarkedRun {
    pub(super) text: String,
    pub(super) marks: Vec<(MarkKey, loro::LoroValue)>,
}

impl MarkedRun {
    /// The marks of the run, as the cascade reads them. A presence mark
    /// stores an empty string, which reads as on.
    pub(super) fn stored_marks(self) -> document::sheet::StyleMarks {
        let mut out = document::sheet::StyleMarks::new();
        for (key, value) in self.marks {
            let text = match value {
                loro::LoroValue::String(text) => text.to_string(),
                _ => String::new(),
            };
            out.insert(key, ambre_core::Opaque::new(text));
        }
        out
    }
}

impl std::fmt::Debug for MarkedRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MarkedRun")
            .field("text", &ambre_core::Redacted::new(&self.text))
            .field("mark_count", &self.marks.len())
            .finish()
    }
}

/// The marked runs a body holds between two code-point offsets.
///
/// `LoroText::slice` answers a plain `String`, so a suffix moved through it
/// would reach its new block with every inline mark stripped. The text the two
/// blocks carry between them must be unchanged (`PROSE-042`), and a mark is
/// part of it. This reads the rich-text value instead and keeps each run's
/// attributes beside its text.
pub(super) fn marked_runs(body: &LoroText, span: Span<DocChar>) -> Vec<MarkedRun> {
    let (start, end) = (span.start.to_usize(), span.end.to_usize());
    let loro::LoroValue::List(runs) = body.get_richtext_value() else {
        return Vec::new();
    };
    let mut taken = Vec::new();
    let mut run_start = 0usize;
    for run in runs.iter() {
        let loro::LoroValue::Map(fields) = run else {
            continue;
        };
        let Some(loro::LoroValue::String(text)) = fields.get("insert") else {
            continue;
        };
        let run_end = run_start + text.chars().count();
        let (from, to) = (run_start.max(start), run_end.min(end));
        if from < to {
            let marks = match fields.get("attributes") {
                Some(loro::LoroValue::Map(attrs)) => attrs
                    .iter()
                    // A null attribute is a mark the run does not carry.
                    .filter(|(_, value)| !matches!(value, loro::LoroValue::Null))
                    .map(|(key, value)| (MarkKey::new(key.clone()), value.clone()))
                    .collect(),
                _ => Vec::new(),
            };
            taken.push(MarkedRun {
                text: text
                    .chars()
                    .skip(from - run_start)
                    .take(to - from)
                    .collect(),
                marks,
            });
        }
        run_start = run_end;
    }
    taken
}

/// Write runs into `target` at `dest`, marks and all.
///
/// Every run lands first and the marks follow, so no expansion policy pulls a
/// neighbouring run into a range that was never marked (`PROSE-007`).
///
/// # Errors
/// The CRDT engine's own refusal of an insertion. A mark the engine refuses is
/// logged rather than raised. The text is the content, and losing it to a
/// rejected attribute would be the worse answer.
pub(super) fn write_runs(
    target: &LoroText,
    dest: Pos<DocChar>,
    runs: &[MarkedRun],
) -> Result<(), document::WriteError> {
    let dest = dest.to_usize();
    let mut at = dest;
    for run in runs {
        target.insert(at, &run.text)?;
        at += run.text.chars().count();
    }
    let mut at = dest;
    for run in runs {
        let len = run.text.chars().count();
        for (key, value) in &run.marks {
            if let Err(e) = target.mark(at..at + len, key.as_str(), value.clone()) {
                // A peer writes the key: the log names its length alone
                // (audit `W460`).
                tracing::warn!(
                    "Prose: the moved text lost a mark, a key of {} bytes: {e:?}",
                    key.as_str().len()
                );
            }
        }
        at += len;
    }
    Ok(())
}

/// A range of code points widened to the grapheme clusters it cuts
/// (`PROSE-124`). The start moves back to the start of its cluster, and the
/// end forward to the end of its own. A range that cuts none comes back as it
/// was.
fn whole_graphemes(text: &str, span: Span<DocChar>) -> Span<DocChar> {
    use unicode_segmentation::UnicodeSegmentation;
    let (start, end) = (span.start, span.end);
    let (mut from, mut to) = (start, end);
    let mut at = Pos::<DocChar>::ZERO;
    for cluster in text.graphemes(true) {
        let next = at + ambre_core::char_len(cluster).as_axis::<DocChar>();
        if at < start && start < next {
            from = at;
        }
        if at < end && end < next {
            to = next;
        }
        if next >= end {
            break;
        }
        at = next;
    }
    Span::<DocChar>::new(from, to)
}

/// The two ends of a range, smaller first. A selection is dragged in either
/// direction, and every caller wants the same pair.
fn normalize(range: Span<DocChar>) -> Span<DocChar> {
    let (a, b) = (range.start, range.end);
    if a <= b {
        range
    } else {
        Span::<DocChar>::new(b, a)
    }
}

/// The unit tests of the `text` module.
#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
