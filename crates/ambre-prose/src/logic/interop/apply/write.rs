//! The writes of an import. Only [`ProseState::write_ops`] writes, driven one
//! slice per pass by the running import of `logic::sliced`. That import first
//! checks the list with [`ProseState::check_import`], so a refusal writes
//! nothing (`PROSE-IO-011`). Its writes then make one step of the history, so
//! one undo takes the file back (`PROSE-IO-051`).

use super::build::{ImportIds, ImportOp, Op, Parent, accepts, build, op_type};
use super::styles::ImportStyles;
use crate::logic::ProseState;
use crate::logic::document;
use crate::logic::document::comment;
use crate::logic::interop::{IrComment, IrSuggestion, ProseIr, Warnings};
use crate::logic::outcome::ProseOutcome;
use crate::logic::tables::Grid;
use crate::logic::text::write_runs;
use crate::message::ProseEvent;
use crate::message::{BlockInit, BlockType, ConversionReport, DocChar, ImportFormat, InteropError};
use ambre_bus::interop::{Direction, InteropAnswer, Steps};
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Comment, Id, Reply, Suggestion};
use ambre_core::index::{Len, Pos};
use ambre_core::{Count, StoredAsI64};
use loro::{LoroValue, TreeID};
use std::collections::HashMap;

/// Where the write of an import list stands between two slices
/// (`PROSE-IO-048`). Each operation names its parent by its place in the
/// list, so the writer keeps the block each one minted.
pub(in crate::logic) struct ImportWriter {
    /// The block each operation written so far minted, in list order.
    minted: Vec<Option<TreeID>>,
    /// The grid of each table written so far, by the place of its operation.
    grids: HashMap<Pos<Op>, Grid>,
    /// The last block each parent holds, so the next lands after it. A cell
    /// starts at the empty paragraph the table minted in it.
    last: HashMap<Parent, TreeID>,
    /// The document's lone empty paragraph, which the file replaces.
    blank: Option<TreeID>,
    /// The top-level blocks written so far, each with the blocks it nests.
    /// A take-back hides them (`PROSE-IO-113`).
    roots: Vec<TreeID>,
    /// The empty paragraph the write hid, once it hid it.
    hidden: Option<TreeID>,
    /// Where each thread's mark lands: the first block written that carries
    /// it, over the runs of that block that carry it. The writer reads it off
    /// each operation as it lands, before the operation gives up its text.
    anchors: HashMap<Id<Comment>, comment::Span>,
    /// The named styles the file brings that the document lacks, and its
    /// defaults. The last slice writes them, beside the annotations
    /// (`PROSE-IO-136`).
    styles: ImportStyles,
    /// Whether the last slice wrote them, so a take-back removes them.
    styles_written: bool,
    /// Whether the last slice wrote the notes of the file, so a take-back
    /// removes them (`PROSE-IO-169`).
    notes_written: bool,
    /// The document defaults the last slice replaced, so a take-back puts
    /// them back (`PROSE-IO-113`).
    defaults_before: Option<document::HeldDefaults>,
}

impl ImportWriter {
    /// A write after the last block of `state`, read once: nothing writes
    /// the document between two slices (`PROSE-IO-100`).
    pub(in crate::logic) fn start(state: &ProseState, styles: ImportStyles) -> Self {
        let tree = document::blocks(&state.doc);
        let roots = document::roots(&tree);
        let blank = match roots.as_slice() {
            [only]
                if document::block_type_of(&tree, only) == Some(BlockType::Paragraph)
                    && document::get_block_text(&state.doc, only).is_empty()
                    && document::children_of(&tree, Some(*only)).is_empty() =>
            {
                Some(*only)
            }
            _ => None,
        };
        let mut last = HashMap::new();
        if let Some(root) = roots.last() {
            last.insert(Parent::Root, *root);
        }
        Self {
            minted: Vec::new(),
            grids: HashMap::new(),
            last,
            blank,
            roots: Vec::new(),
            hidden: None,
            anchors: HashMap::new(),
            styles,
            styles_written: false,
            notes_written: false,
            defaults_before: None,
        }
    }

    /// How many operations the writer wrote.
    pub(in crate::logic) fn written(&self) -> Count<Steps> {
        Count::<Steps>::of(self.minted.len())
    }
}

/// The threads and the suggestions an import writes beside its blocks, each
/// with the id the builder marked its runs with. The running import keeps
/// them until its last slice, which writes them.
pub(in crate::logic) struct ImportAnnotations {
    ids: ImportIds,
    comments: Vec<IrComment>,
    suggestions: Vec<IrSuggestion>,
    now: ambre_core::Instant<ambre_core::Authored>,
}

impl ImportAnnotations {
    /// Whether the file brought no thread and no suggestion.
    pub(in crate::logic) fn is_empty(&self) -> bool {
        self.comments.is_empty() && self.suggestions.is_empty()
    }
}

fn author_text(name: Option<&ambre_core::Validated<ambre_core::DisplayName>>) -> String {
    name.map(|name| name.as_str().to_owned())
        .unwrap_or_default()
}

impl ImportWriter {
    /// Fold the thread marks of `op`, the operation written last, into the
    /// anchors.
    fn anchor(&mut self, op: &ImportOp) {
        let (ImportOp::Block { runs, .. }, Some(Some(block))) = (op, self.minted.last()) else {
            return;
        };
        let block = *block;
        let mut at = Pos::<DocChar>::ZERO;
        for run in runs {
            let end = at + Len::<DocChar>::of(run.text.chars().count());
            for (key, value) in &run.marks {
                if key.root() != crate::logic::document::mark::MarkRoot::Comment.as_str() {
                    continue;
                }
                let LoroValue::String(id) = value else {
                    continue;
                };
                let Ok(id) = Id::<Comment>::parse_str(id) else {
                    continue;
                };
                self.anchors
                    .entry(id)
                    .and_modify(|span| {
                        if span.block == block {
                            span.end = end;
                        }
                    })
                    .or_insert(comment::Span {
                        block,
                        start: at,
                        end,
                    });
            }
            at = end;
        }
    }
}

impl ProseState {
    /// Bring a file in after the last block (`PROSE-IO-027`). A file that
    /// does not read changes nothing (`PROSE-IO-011`). The operations land
    /// one slice per pass, and one undo takes them back (`PROSE-IO-048`,
    /// `PROSE-IO-051`).
    pub(in crate::logic) fn import_document(
        &mut self,
        format: ImportFormat,
        read: Result<(ProseIr, ConversionReport), InteropError>,
        now: ambre_core::Instant<ambre_core::Authored>,
    ) -> ProseOutcome {
        let _ = format;
        let (ir, report) = match read {
            Ok(read) => read,
            Err(e) => {
                return ProseOutcome::display_only(vec![ProseEvent::Interop(
                    InteropAnswer::failed(Direction::Import, e),
                )]);
            }
        };
        // A file that carries pictures stores them first, and lands whole
        // once every address answered (`PROSE-FEAT-319`).
        self.upload_pictures(ir, report, now)
    }

    /// Land the form `ir` of a file whose pictures, if any, hold their
    /// addresses: build the list, then start the import.
    pub(crate) fn land_import(
        &mut self,
        ir: ProseIr,
        report: ConversionReport,
        now: ambre_core::Instant<ambre_core::Authored>,
    ) -> ProseOutcome {
        let mut warnings = Warnings::from_report(report);
        // An annotation is stamped with the importing session's identity, as
        // one written by hand is (`PROSE-FEAT-262`, `PROSE-FEAT-077`).
        let ids = self.my_user_id.map(|_| ImportIds {
            threads: ir
                .comments
                .iter()
                .map(|_| self.ids.mint::<Id<Comment>>())
                .collect(),
            suggestions: ir
                .suggestions
                .iter()
                .map(|_| self.ids.mint::<Id<Suggestion>>())
                .collect(),
        });
        // A suggestion keeps its author and no date, so a dated tracked
        // change loses its date, and the report says so (`PROSE-IO-118`).
        if ids.is_some() {
            for _ in ir.suggestions.iter().filter(|s| s.date.is_some()) {
                warnings.unsupported(crate::message::UnsupportedFeature::SuggestionDate);
            }
        }
        let mut styles = ImportStyles::of(
            &ir.styles,
            &document::sheet::read_sheet(&self.doc, &self.roots),
        );
        styles.page = ir.meta.page;
        // A file that gives its page lays its lines out as an office suite
        // does. Where its defaults say nothing, a paragraph that sets no
        // spacing is spaced single (`PROSE-IO-170`).
        if styles.page.is_some() && styles.line.is_none() {
            styles.line = crate::message::LineSpacingMultiple::new(1.0);
        }
        styles.bands = (ir.meta.header.clone(), ir.meta.footer.clone());
        // A footnote needs no identity: the import mints its id, and its
        // calls carry it (`PROSE-IO-169`).
        styles.notes = ir
            .footnotes
            .iter()
            .map(|note| super::styles::ImportNote {
                ordinal: note.ordinal,
                id: self.ids.mint(),
                runs: note_runs(&note.runs),
                paragraph: super::styles::paragraph_of(&note.format),
            })
            .collect();
        let ops = build(&ir, ids.as_ref(), &styles, &mut warnings);
        styles.report(&ir.styles, &mut warnings);
        // The list now carries the text of the blocks, so the form gives up
        // its own copy before the first write.
        let ProseIr {
            blocks,
            footnotes,
            comments,
            suggestions,
            ..
        } = ir;
        drop((blocks, footnotes));
        let annotations = ids.map(|ids| ImportAnnotations {
            ids,
            comments,
            suggestions,
            now,
        });
        self.start_import(ops, warnings.report(), annotations, styles)
    }

    /// The entry of each thread and each suggestion the import marked. It
    /// lands in the commit of the last slice, in the step of the blocks, so
    /// one undo takes the file back whole (`PROSE-IO-051`). A thread anchors
    /// on the span of `anchors`, the first block its mark covers, as a
    /// hand-made one does. A thread no run names anchors nowhere, so it is
    /// not written.
    pub(in crate::logic) fn write_annotations(
        &self,
        annotations: &ImportAnnotations,
        anchors: &HashMap<Id<Comment>, comment::Span>,
    ) -> Result<(), document::WriteError> {
        let user = self.my_user_id.ok_or(document::WriteError::NoIdentity)?;
        for (id, thread) in annotations.ids.threads.iter().zip(&annotations.comments) {
            let Some(span) = anchors.get(id).copied() else {
                continue;
            };
            let entry = self.write_thread(id, span)?;
            entry.insert(
                document::AnnotKey::Resolved,
                thread.resolved == ambre_core::ThreadState::Resolved,
            )?;
            let replies = comment::replies_of(&entry).ok_or(document::WriteError::Refused(
                document::RefusalCause::NoReplyList,
            ))?;
            for reply in &thread.replies {
                let map = replies
                    .push_container(loro::LoroMap::new())
                    .map(document::Fields::<document::ReplyKey>::new)?;
                map.insert(
                    document::ReplyKey::Id,
                    self.ids.mint::<Id<Reply>>().to_hyphenated(),
                )?;
                map.insert(
                    document::ReplyKey::Author,
                    author_text(reply.author.as_ref()),
                )?;
                map.insert(document::ReplyKey::User, user.to_string())?;
                let created = reply.created_at.unwrap_or(annotations.now);
                map.insert(document::ReplyKey::Created, created.to_i64_saturating())?;
                let body = map.insert_container(document::ReplyKey::Text, loro::LoroText::new())?;
                body.insert(0, &reply.text)?;
            }
        }
        #[cfg(test)]
        if crate::logic::sliced::fault::strikes_after_threads() {
            return Err(document::WriteError::Engine(loro::LoroError::LockError));
        }
        let annots = document::annots(&self.doc);
        for (id, suggestion) in annotations
            .ids
            .suggestions
            .iter()
            .zip(&annotations.suggestions)
        {
            let entry = annots
                .insert_container(&id.to_hyphenated(), loro::LoroMap::new())
                .map(document::Fields::<document::AnnotKey>::new)?;
            entry.insert(
                document::AnnotKey::Kind,
                document::AnnotKind::Suggestion.as_str(),
            )?;
            entry.insert(
                document::AnnotKey::Author,
                author_text(suggestion.author.as_ref()),
            )?;
            entry.insert(document::AnnotKey::User, user.to_string())?;
        }
        Ok(())
    }

    /// Check `ops` before the first write: answer the refusal the write
    /// would meet, or `Ok` when every write lands (`PROSE-IO-011`).
    ///
    /// The tree refuses an import write on one ground alone: a block under a
    /// parent the nesting rule forbids (`PROSE-040`). An operation's parent is
    /// an earlier operation, so its type is known before any block exists.
    /// The check follows [`Self::write_ops`] on the rest: an operation whose
    /// parent was not minted is skipped, never refused. One write alone
    /// reads the document: the first top-level block lands after the last
    /// one. The root takes every type the check lets through.
    ///
    /// The check holds the list alone. A copy of the document to rehearse on
    /// held about as much memory as the import itself (the `Prose import,
    /// transient` row of `ambre-spec-budgets.md section 6`).
    ///
    /// # Errors
    /// The nesting refusal, before anything is written.
    pub(in crate::logic) fn check_import(ops: &[ImportOp]) -> Result<(), ProseOutcome> {
        let mut minted = Vec::with_capacity(ops.len());
        for (index, op) in ops.iter().enumerate() {
            let parent = op.parent();
            let placed = match parent {
                Parent::Root => true,
                Parent::Op(at) => at.to_usize() < index && minted.get(at.to_usize()) == Some(&true),
                Parent::Cell { table, at } => {
                    table.to_usize() < index
                        && minted.get(table.to_usize()) == Some(&true)
                        && matches!(
                            ops.get(table.to_usize()),
                            Some(ImportOp::Table { rows, cols, .. })
                                if at.row.to_usize() < rows.to_usize()
                                    && at.col.to_usize() < cols.to_usize()
                        )
                }
            };
            let refused = op_type(ops, Pos::<Op>::from_usize(index))
                .is_some_and(|kind| !accepts(ops, parent, kind));
            if placed && refused {
                return Err(Self::err_nesting());
            }
            minted.push(placed);
        }
        Ok(())
    }

    /// Write at most `room` operations of `ops`, uncommitted, from where
    /// `writer` stands. Answers how many it wrote: fewer than `room` only at
    /// the end of the list (`PROSE-IO-048`). Each operation written gives up
    /// its text, which the document now holds.
    ///
    /// # Errors
    /// The refusal to answer with. Writes made before it stay pending.
    pub(in crate::logic) fn write_ops(
        &mut self,
        writer: &mut ImportWriter,
        ops: &mut [ImportOp],
        room: Count<Steps>,
    ) -> Result<Count<Steps>, ProseOutcome> {
        let start = writer.minted.len();
        let end = ops.len().min(start.saturating_add(room.get() as usize));
        for op in ops.get_mut(start..end).unwrap_or_default() {
            #[cfg(test)]
            if crate::logic::sliced::fault::strikes(writer.written()) {
                return Err(Self::err_write(document::WriteError::Engine(
                    loro::LoroError::LockError,
                )));
            }
            self.write_op(writer, op)?;
            writer.anchor(op);
            op.release();
        }
        Ok(Count::<Steps>::of(end - start))
    }

    /// Write one operation, uncommitted, after what `writer` wrote last.
    fn write_op(&mut self, writer: &mut ImportWriter, op: &ImportOp) -> Result<(), ProseOutcome> {
        let ImportWriter {
            minted,
            grids,
            last,
            roots,
            blank,
            styles,
            ..
        } = writer;
        // A file that gives its page states the spacing of each paragraph
        // itself, so the empty paragraph carries none (`PROSE-IO-158`).
        let blank = if styles.page.is_some() { None } else { *blank };
        let parent = op.parent();
        let parent_id = match parent {
            Parent::Root => None,
            Parent::Op(index) => minted.get(index.to_usize()).copied().flatten(),
            Parent::Cell { table, at } => {
                let cell = grids.get(&table).and_then(|grid| grid.cell(at));
                if cell.is_none() {
                    minted.push(None);
                    return Ok(());
                }
                cell
            }
        };
        if !matches!(parent, Parent::Root) && parent_id.is_none() {
            minted.push(None);
            return Ok(());
        }
        // The first paragraph of a cell fills the one the table minted.
        if let Parent::Cell { .. } = parent
            && let ImportOp::Block {
                init: BlockInit::Paragraph,
                runs,
                tabs,
                style,
                paragraph,
                ..
            } = op
            && !last.contains_key(&parent)
            && let Some(cell) = parent_id
            && let Some(first) = document::children_of(&document::blocks(&self.doc), Some(cell))
                .first()
                .copied()
        {
            if let Err(e) = write_runs(
                &document::get_block_text(&self.doc, &first),
                Pos::<DocChar>::ZERO,
                runs,
            ) {
                return Err(Self::err_write(e));
            }
            if let Some(style) = style
                && let Err(e) = self.write_block_style(&first, style)
            {
                return Err(Self::err_write(e));
            }
            if let Err(e) = self.write_tab_stops(&first, tabs) {
                return Err(Self::err_write(e));
            }
            if let Err(e) = self.write_own_paragraph(&first, paragraph) {
                return Err(Self::err_write(e));
            }
            last.insert(parent, first);
            minted.push(Some(first));
            return Ok(());
        }
        let after = last.get(&parent).copied();
        let id = match op {
            ImportOp::Block {
                init,
                runs,
                tabs,
                style,
                paragraph,
                ..
            } => {
                let id = self.mint_placed(parent_id, after, init.block_type())?;
                if let Err(e) = self.write_init(&id, init) {
                    return Err(Self::err_write(e));
                }
                if let Some(style) = style
                    && let Err(e) = self.write_block_style(&id, style)
                {
                    return Err(Self::err_write(e));
                }
                if let Err(e) = self.write_tab_stops(&id, tabs) {
                    return Err(Self::err_write(e));
                }
                // A file that replaces the empty paragraph gives each of its
                // top-level paragraphs that paragraph's style, as a split
                // would. A new document so keeps its spacing (`PROSE-UI-303`).
                // A paragraph under a style of the file takes that style's
                // spacing instead.
                if parent == Parent::Root
                    && matches!(init, BlockInit::Paragraph)
                    && style.is_none()
                    && let Some(blank) = blank
                    && let Err(e) = self.carry_paragraph_style(&blank, &id)
                {
                    return Err(Self::err_write(e));
                }
                // The paragraph's own properties win over the carried ones.
                if let Err(e) = self.write_own_paragraph(&id, paragraph) {
                    return Err(Self::err_write(e));
                }
                // An empty paragraph keeps the look of its mark.
                if runs.iter().all(|run| run.text.is_empty())
                    && let Some(mark) = runs.first()
                    && let Some(node) = document::node_of(&document::blocks(&self.doc), &id)
                    && let Err(e) = document::write_mark_look(&node, &mark.marks)
                {
                    return Err(Self::err_write(e));
                }
                if init.block_type().has_body()
                    && let Err(e) = write_runs(
                        &document::get_block_text(&self.doc, &id),
                        Pos::<DocChar>::ZERO,
                        runs,
                    )
                {
                    return Err(Self::err_write(e));
                }
                id
            }
            ImportOp::Table {
                rows,
                cols,
                widths,
                rules,
                heights,
                whole,
                borders,
                ..
            } => {
                let id = self.mint_table(parent_id, after, *rows, *cols)?;
                // The widths of the source replace the default ones, column
                // for column (`PROSE-IO-151`).
                if let Some(list) = document::col_widths_read(&document::blocks(&self.doc), &id) {
                    for (index, width) in widths.iter().enumerate() {
                        if let Err(e) = list.set(index, f64::from(width.get())) {
                            return Err(Self::err_write(e));
                        }
                    }
                }
                if let Some(grid) = Grid::read(&document::blocks(&self.doc), &id) {
                    // A table of no lines lands with cells of no border,
                    // which draw no hairline (`PROSE-IO-154`).
                    if *rules == ambre_prose_form::TableRules::Hidden {
                        let tree = document::blocks(&self.doc);
                        for cell in grid.cells.iter().flatten() {
                            let Some(attrs) =
                                document::node_of(&tree, cell).and_then(|n| document::attrs_at(&n))
                            else {
                                continue;
                            };
                            for key in [
                                document::AttrKey::EdgeTop,
                                document::AttrKey::EdgeBottom,
                                document::AttrKey::EdgeLeft,
                                document::AttrKey::EdgeRight,
                            ] {
                                if let Err(e) = attrs.insert(key, 0.0) {
                                    return Err(Self::err_write(e));
                                }
                            }
                        }
                    }
                    // A row keeps its height, and a cell its border
                    // (`PROSE-IO-171`).
                    let tree = document::blocks(&self.doc);
                    for (row, height) in grid.rows.iter().zip(heights) {
                        let Some(height) = height else { continue };
                        let Some(attrs) =
                            document::node_of(&tree, row).and_then(|n| document::attrs_at(&n))
                        else {
                            continue;
                        };
                        if let Err(e) =
                            attrs.insert(document::AttrKey::RowHeight, f64::from(height.get()))
                        {
                            return Err(Self::err_write(e));
                        }
                    }
                    for (row, whole) in grid.rows.iter().zip(whole) {
                        if !whole {
                            continue;
                        }
                        let Some(attrs) =
                            document::node_of(&tree, row).and_then(|n| document::attrs_at(&n))
                        else {
                            continue;
                        };
                        if let Err(e) = attrs.insert(document::AttrKey::RowWhole, true) {
                            return Err(Self::err_write(e));
                        }
                    }
                    for (cells, row_borders) in grid.cells.iter().zip(borders) {
                        for (cell, border) in cells.iter().zip(row_borders) {
                            let Some(border) = border else { continue };
                            let Some(attrs) =
                                document::node_of(&tree, cell).and_then(|n| document::attrs_at(&n))
                            else {
                                continue;
                            };
                            let width = f64::from(border.width.get());
                            for key in [
                                document::AttrKey::EdgeTop,
                                document::AttrKey::EdgeBottom,
                                document::AttrKey::EdgeLeft,
                                document::AttrKey::EdgeRight,
                            ] {
                                if let Err(e) = attrs.insert(key, width) {
                                    return Err(Self::err_write(e));
                                }
                            }
                            if let Some(color) = border.color
                                && let Err(e) = attrs.insert(
                                    document::AttrKey::EdgeColor,
                                    format!("#{:06x}", color.bits()),
                                )
                            {
                                return Err(Self::err_write(e));
                            }
                        }
                    }
                    grids.insert(Pos::<Op>::from_usize(minted.len()), grid);
                }
                id
            }
            ImportOp::Image {
                address,
                alt,
                caption,
                size,
                align,
                indent,
                room,
                ..
            } => {
                let id = self.write_imported_image(
                    parent_id,
                    after,
                    address,
                    (alt, caption),
                    *size,
                    *align,
                )?;
                if indent.get() > 0.0 || room.get() > 0.0 {
                    // The room of its line stands above the picture
                    // (`PROSE-IO-163`).
                    let paragraph = crate::message::ParagraphStyle {
                        indent_left: (indent.get() > 0.0).then_some(*indent),
                        space_before: (room.get() > 0.0).then_some(*room),
                        ..crate::message::ParagraphStyle::default()
                    };
                    if let Err(e) = self.write_own_paragraph(&id, &paragraph) {
                        return Err(Self::err_write(e));
                    }
                }
                id
            }
        };
        if parent == Parent::Root {
            roots.push(id);
        }
        last.insert(parent, id);
        minted.push(Some(id));
        Ok(())
    }

    /// Close a write that reached the end of its list: the document's lone
    /// empty paragraph gives way to the file. Answers where each thread the
    /// file marked anchors.
    ///
    /// # Errors
    /// The refusal to answer with.
    pub(in crate::logic) fn finish_write(
        &self,
        writer: &mut ImportWriter,
    ) -> Result<HashMap<Id<Comment>, comment::Span>, ProseOutcome> {
        if let Some(blank) = writer.blank {
            if let Err(e) = document::hide_block(&self.doc, &document::blocks(&self.doc), &blank) {
                return Err(Self::err_write(e));
            }
            writer.hidden = Some(blank);
        }
        for (id, style) in &writer.styles.written {
            if let Err(e) = document::sheet::write_named_style(&self.doc, id, style) {
                return Err(Self::err_write(e));
            }
            writer.styles_written = true;
        }
        // Each footnote of the file lands as a note, which its calls in the
        // blocks already name (`PROSE-IO-169`).
        for note in &writer.styles.notes {
            if let Err(e) = self.write_imported_note(note) {
                return Err(Self::err_write(e));
            }
            writer.notes_written = true;
        }
        // A file that replaces the lone empty paragraph is the document: its
        // defaults become the document's (`PROSE-IO-140`). A file brought
        // into a document of its own leaves the document's.
        if writer.hidden.is_some() {
            writer.defaults_before = Some(document::hold_defaults(&self.doc));
            if let Err(e) = writer.styles.write_defaults(&self.doc) {
                return Err(Self::err_write(e));
            }
            // The page of the file becomes the document's. A page the
            // register refuses, under the content floor, keeps the document's.
            // So do its header and its footer (`PROSE-IO-165`).
            let (header, footer) = &writer.styles.bands;
            for (side, band) in [
                (crate::logic::bands::Side::Header, header),
                (crate::logic::bands::Side::Footer, footer),
            ] {
                if let Some(band) = band
                    && let Err(e) = self.write_imported_band(side, band)
                {
                    return Err(Self::err_write(e));
                }
            }
            let bands = document::read_bands(&self.doc, &self.roots);
            let line = |shown: bool, band: document::Band| {
                band.block.filter(|_| shown).map(|id| self.band_line(&id))
            };
            let lines = (
                line(header.is_some(), bands.header),
                line(footer.is_some(), bands.footer),
            );
            if let Some(mut page) = writer.styles.page {
                let mm = |length: ambre_core::PrintLength<ambre_core::Pt>| {
                    length.in_unit::<ambre_core::Mm>()
                };
                // The margin of a file holds its band, which a Prose band
                // takes inside the margins. So the margin gives the band's
                // height back, kept to the twip (`PROSE-IO-166`).
                let less =
                    |margin: ambre_core::PrintLength<ambre_core::Pt>,
                     line: Option<ambre_core::PrintLength<ambre_core::Pt>>| {
                        line.map_or(margin, |line| {
                            let left = (margin.get() - line.get()).max(0.0);
                            ambre_core::PrintLength::new((left * 20.0).round() / 20.0)
                        })
                    };
                page.margins.top = less(page.margins.top, lines.0);
                page.margins.bottom = less(page.margins.bottom, lines.1);
                let _ = document::write_whole_page_format(
                    &self.doc,
                    document::PageFormat {
                        width: mm(page.width),
                        height: mm(page.height),
                        margin_top: mm(page.margins.top),
                        margin_bottom: mm(page.margins.bottom),
                        margin_left: mm(page.margins.left),
                        margin_right: mm(page.margins.right),
                    },
                );
            }
        }
        Ok(std::mem::take(&mut writer.anchors))
    }

    /// Take back what `writer` wrote, uncommitted, from the record it kept
    /// rather than from the history (`PROSE-IO-113`). Each top-level block
    /// it wrote is hidden with what it nests, as a deletion hides a block.
    /// The empty paragraph it hid shows again. Each thread and suggestion
    /// entry of `annotations` leaves the annotation map: the import minted
    /// their ids, so no other entry holds one.
    ///
    /// # Errors
    /// The CRDT engine's refusal. The writes made before it stay pending.
    pub(in crate::logic) fn take_back_import(
        &self,
        writer: &ImportWriter,
        annotations: Option<&ImportAnnotations>,
    ) -> Result<(), document::WriteError> {
        let tree = document::blocks(&self.doc);
        for root in &writer.roots {
            if document::node_of(&tree, root).is_some() {
                document::hide_block(&self.doc, &tree, root)?;
            }
        }
        if let Some(blank) = writer.hidden {
            document::Fields::new(tree.get_meta(blank)?).delete(document::NodeKey::Hidden)?;
        }
        // The import wrote each style the document lacked, so no other
        // entry holds its key.
        if let Some(held) = &writer.defaults_before {
            document::restore_defaults(&self.doc, held)?;
        }
        if writer.styles_written {
            for (id, _) in &writer.styles.written {
                document::sheet::remove_named_style(&self.doc, id)?;
            }
        }
        // The import minted each note's id, so no other entry holds one.
        if writer.notes_written {
            for note in &writer.styles.notes {
                if let Some(block) = document::note::block(&self.doc, &self.roots, &note.id) {
                    document::blocks(&self.doc).delete(block)?;
                }
                if document::note::entry(&self.doc, &self.roots, &note.id).is_some() {
                    document::annots(&self.doc).delete(&note.id.to_hyphenated())?;
                }
            }
        }
        let Some(annotations) = annotations else {
            return Ok(());
        };
        let annots = document::annots(&self.doc);
        let keys = annotations
            .ids
            .threads
            .iter()
            .map(Id::to_hyphenated)
            .chain(annotations.ids.suggestions.iter().map(Id::to_hyphenated));
        for key in keys {
            if annots.get(&key).is_some() {
                annots.delete(&key)?;
            }
        }
        Ok(())
    }
}

impl ProseState {
    /// Name the style `style` on the block `id` (`PROSE-FEAT-020`).
    fn write_block_style(
        &self,
        id: &TreeID,
        style: &crate::message::StyleId,
    ) -> Result<(), document::WriteError> {
        let tree = document::blocks(&self.doc);
        let node = document::node_of(&tree, id).ok_or(document::WriteError::Refused(
            document::RefusalCause::NewBlockVanished,
        ))?;
        node.insert(document::NodeKey::Style, style.as_str())?;
        Ok(())
    }

    /// Write the paragraph properties an imported block sets of its own.
    /// The entry and the block of an imported note, its text written with
    /// its marks and its paragraph with its own properties (`PROSE-IO-169`).
    fn write_imported_note(
        &self,
        note: &super::styles::ImportNote,
    ) -> Result<(), document::WriteError> {
        let block = self.write_note(&note.id, "")?;
        write_runs(
            &document::get_block_text(&self.doc, &block),
            Pos::<DocChar>::ZERO,
            &note.runs,
        )?;
        self.write_own_paragraph(&block, &note.paragraph)
    }

    fn write_own_paragraph(
        &self,
        id: &TreeID,
        paragraph: &crate::message::ParagraphStyle,
    ) -> Result<(), document::WriteError> {
        if paragraph.is_empty() {
            return Ok(());
        }
        let tree = document::blocks(&self.doc);
        let node = document::node_of(&tree, id).ok_or(document::WriteError::Refused(
            document::RefusalCause::NewBlockVanished,
        ))?;
        document::write_paragraph_style(&node, paragraph)
    }

    /// Write the stops an imported block carries (`PROSE-FEAT-353`).
    fn write_tab_stops(
        &self,
        id: &TreeID,
        tabs: &[crate::message::TabStop],
    ) -> Result<(), document::WriteError> {
        if tabs.is_empty() {
            return Ok(());
        }
        let tree = document::blocks(&self.doc);
        let node = document::node_of(&tree, id).ok_or(document::WriteError::Refused(
            document::RefusalCause::BlockVanished,
        ))?;
        for &stop in tabs {
            document::write_tab_stop(&node, None, Some(stop))?;
        }
        Ok(())
    }
}

/// The runs of a note as the document writes them. Word sets a space after
/// the number of a note, LibreOffice a tab. The note's own number stands in
/// for them here, so the text loses them (`PROSE-IO-169`).
fn note_runs(runs: &[ambre_prose_form::IrRun]) -> Vec<crate::logic::text::MarkedRun> {
    let mut leading = true;
    runs.iter()
        .filter_map(|run| {
            let mut marked = super::build::marked_of(run);
            if leading {
                marked.text = marked.text.trim_start_matches([' ', '\t']).to_owned();
                leading = marked.text.is_empty();
            }
            (!marked.text.is_empty()).then_some(marked)
        })
        .collect()
}
