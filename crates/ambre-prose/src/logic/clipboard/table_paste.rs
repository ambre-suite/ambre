//! A paste that holds a table (`PROSE-UI-225`) or a picture between its texts
//! (`PROSE-UI-527`).
//!
//! The markup module lays each table out on its grid. A merged cell is one
//! cell, and the slots it covers point back at it. The paste mints a table
//! of that grid and fills each cell with its blocks. It writes one region per
//! merged cell, the record a merge command writes. The whole paste is one
//! commit, so one undo takes it back.
//!
//! A picture is a child of the root alone. Each one lands at its place when
//! the caret's block is one too. Otherwise they land in their order after the
//! root block that holds the caret. The pictures of a pasted table land after
//! that table.

use ambre_core::index::{Len, Pos};
use loro::TreeID;

use ambre_prose_form::clip::{
    ClipBlock, ClipCell, ClipCover, ClipItem, ClipKind, ClipPicture, ClipTable, PASTE_MAX_CELLS,
};

use super::blocks::clip_picture;
use super::{init, len_of, marked};
use crate::logic::ProseState;
use crate::logic::document;
use crate::logic::outcome::{ProseOutcome, block_id};
use crate::logic::tables::{Grid, next_stamp};
use crate::logic::text::{marked_runs, write_runs};
use crate::message::DocChar;
use crate::message::{BlockInit, BlockType, ProseEvent};
use ambre_bus::app::grid::{CellPos, Col, Row};
use ambre_core::index::Span;

/// Where the pasted items land around the paragraph of the caret.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Landing {
    /// The paragraph splits at the caret, and the items land between its
    /// two halves.
    Split,
    /// The items land before the paragraph, which keeps its text. A table or a
    /// picture pasted at its start thus leaves no empty one above it.
    Before,
}

/// The block the last pasted item ended in, and the offset after it.
type Caret = (TreeID, Pos<DocChar>);

impl ProseState {
    /// Write `items` at `at`, in one commit. A first block joins the
    /// paragraph at `at`, and a last block takes the text that followed
    /// `at`, as a paste of blocks does. A last table or picture is followed
    /// by a paragraph that takes that text, so the caret has a place after it.
    pub(super) fn paste_items(
        &mut self,
        at: (TreeID, Pos<DocChar>),
        items: Vec<ClipItem>,
    ) -> ProseOutcome {
        let Some(body) = self.body_of(&at.0) else {
            return Self::err_no_block(&at.0);
        };
        let pos = at.1;
        let len = Len::<DocChar>::of(body.len_unicode()).as_end();
        if pos > len {
            return Self::err_bad_range();
        }
        let root = self.root_of(at.0);
        let beside = root == at.0;
        let opens = match items.first() {
            Some(ClipItem::Table(_)) => true,
            Some(ClipItem::Block(block)) => beside && clip_picture(block).is_some(),
            None => false,
        };
        let landing = if opens && pos == Pos::<DocChar>::ZERO {
            Landing::Before
        } else {
            Landing::Split
        };
        let tail = match landing {
            Landing::Split => marked_runs(&body, Span::<DocChar>::new(pos, len)),
            Landing::Before => Vec::new(),
        };
        if landing == Landing::Split
            && pos < len
            && let Err(e) = body.delete(pos.to_usize(), len.len_from(pos).to_usize())
        {
            return Self::err_write(e);
        }
        // The block the next item lands after; `None` lands it before `at`.
        let mut previous = match landing {
            Landing::Split => Some(at.0),
            Landing::Before => None,
        };
        let mut caret: Option<Caret> = match landing {
            Landing::Split => Some(at),
            Landing::Before => None,
        };
        let mut joins = !opens;
        let mut late: Vec<ClipPicture> = Vec::new();
        for item in items {
            let pictures = match item {
                ClipItem::Block(ClipBlock {
                    kind: ClipKind::Picture(picture),
                    ..
                }) => vec![*picture],
                ClipItem::Block(block) => {
                    let placed = if std::mem::take(&mut joins) {
                        self.join_first(at, len, &block)
                    } else {
                        self.place_block(at.0, previous, &block)
                    };
                    match placed {
                        Ok(end) => {
                            previous = Some(end.0);
                            caret = Some(end);
                        }
                        Err(refused) => return refused,
                    }
                    continue;
                }
                ClipItem::Table(mut table) => {
                    let pictures = pictures_of(&mut table);
                    joins = false;
                    match self.place_table(at.0, previous, &table) {
                        Ok(id) => previous = Some(id),
                        Err(refused) => return refused,
                    }
                    caret = None;
                    pictures
                }
            };
            if !beside {
                late.extend(pictures);
                continue;
            }
            for picture in pictures {
                joins = false;
                match self.place_picture(at.0, previous, &picture) {
                    Ok(id) => previous = Some(id),
                    Err(refused) => return refused,
                }
                caret = None;
            }
        }
        let mut under = root;
        for picture in late {
            match self.place_picture(root, Some(under), &picture) {
                Ok(id) => under = id,
                Err(refused) => return refused,
            }
        }
        let caret = match (landing, caret) {
            (Landing::Split, Some((id, offset))) => {
                let text = document::get_block_text(&self.doc, &id);
                if let Err(e) = write_runs(&text, offset, &tail) {
                    return Self::err_write(e);
                }
                (id, offset)
            }
            (Landing::Split, None) => {
                let empty = ClipBlock {
                    kind: ClipKind::Paragraph,
                    runs: Vec::new(),
                };
                match self.place_block(at.0, previous, &empty) {
                    Ok((id, _)) => {
                        let text = document::get_block_text(&self.doc, &id);
                        if let Err(e) = write_runs(&text, Pos::<DocChar>::ZERO, &tail) {
                            return Self::err_write(e);
                        }
                        (id, Pos::<DocChar>::ZERO)
                    }
                    Err(refused) => return refused,
                }
            }
            (Landing::Before, Some(caret)) => caret,
            (Landing::Before, None) => (at.0, Pos::<DocChar>::ZERO),
        };
        self.commit_with(vec![ProseEvent::CaretPlaced {
            block: block_id(caret.0),
            offset: caret.1,
        }])
    }

    /// Write the first pasted block into the paragraph at `at`, which takes
    /// its type when it is empty.
    fn join_first(
        &mut self,
        at: (TreeID, Pos<DocChar>),
        len: Pos<DocChar>,
        block: &ClipBlock,
    ) -> Result<Caret, ProseOutcome> {
        if len == Pos::<DocChar>::ZERO {
            self.adopt(&at.0, block)?;
        }
        let text = document::get_block_text(&self.doc, &at.0);
        write_runs(&text, at.1, &marked(block)).map_err(Self::err_write)?;
        Ok((at.0, at.1 + len_of(block)))
    }

    /// Mint a block after `previous`, or before `target` when none, and
    /// write `block` into it.
    fn place_block(
        &self,
        target: TreeID,
        previous: Option<TreeID>,
        block: &ClipBlock,
    ) -> Result<Caret, ProseOutcome> {
        let init = init(&block.kind);
        let id = self.mint_beside(target, previous, init.block_type())?;
        self.write_init(&id, &init).map_err(Self::err_write)?;
        let text = document::get_block_text(&self.doc, &id);
        write_runs(&text, Pos::<DocChar>::ZERO, &marked(block)).map_err(Self::err_write)?;
        Ok((id, len_of(block).as_end()))
    }

    /// Mint a block of `kind` after `previous`, or before `target` when
    /// none.
    fn mint_beside(
        &self,
        target: TreeID,
        previous: Option<TreeID>,
        kind: BlockType,
    ) -> Result<TreeID, ProseOutcome> {
        let id = self.mint_placed(None, Some(previous.unwrap_or(target)), kind)?;
        if previous.is_none() {
            document::blocks(&self.doc)
                .mov_before(id, target)
                .map_err(Self::err_write)?;
        }
        Ok(id)
    }

    /// Mint a table of `table`'s grid after `previous`, or before `target`
    /// when none, fill its cells and write its merged cells as regions.
    fn place_table(
        &self,
        target: TreeID,
        previous: Option<TreeID>,
        table: &ClipTable,
    ) -> Result<TreeID, ProseOutcome> {
        let rows = Len::<Row>::of(table.rows.len());
        let cols = Len::<Col>::of(
            table
                .rows
                .iter()
                .map(|row| row.cells.len())
                .max()
                .unwrap_or(0),
        );
        // Any page writes the HTML a paste reads, and a row of no cell still
        // becomes a row as wide as the widest. A table past the cell bound is
        // refused whole, before a node is minted (`PROSE-157`, audit `W461`).
        let cells = u64::try_from(table.rows.len())
            .unwrap_or(u64::MAX)
            .saturating_mul(u64::from(cols.get()));
        if cells > u64::from(PASTE_MAX_CELLS.get()) {
            return Err(Self::err_bad_range());
        }
        let id = self.mint_table(None, Some(previous.unwrap_or(target)), rows, cols)?;
        if previous.is_none() {
            document::blocks(&self.doc)
                .mov_before(id, target)
                .map_err(Self::err_write)?;
        }
        let Some(grid) = Grid::read(&document::blocks(&self.doc), &id) else {
            return Err(Self::err_no_block(&id));
        };
        for (row, cells) in table.rows.iter().enumerate() {
            for (col, cell) in cells.cells.iter().enumerate() {
                let at = CellPos::new(Pos::<Row>::from_usize(row), Pos::<Col>::from_usize(col));
                let (ClipCell::Own(blocks), Some(cell_id)) = (cell, grid.cell(at)) else {
                    continue;
                };
                self.fill_cell(cell_id, blocks)?;
                if let Some(extent) = grid.cell(extent_of(table, at))
                    && extent != cell_id
                {
                    self.write_region(&id, &cell_id, &extent, next_stamp(&self.doc))
                        .map_err(Self::err_write)?;
                }
            }
        }
        Ok(id)
    }

    /// Write `blocks` into a fresh cell, whose one empty paragraph takes the
    /// first. A kind a cell does not hold, a code block, lands as a
    /// paragraph.
    fn fill_cell(&self, cell: TreeID, blocks: &[ClipBlock]) -> Result<(), ProseOutcome> {
        let tree = document::blocks(&self.doc);
        let Some(mut previous) = document::children_of(&tree, Some(cell)).first().copied() else {
            return Err(Self::err_no_block(&cell));
        };
        for (index, block) in blocks.iter().enumerate() {
            let init = match init(&block.kind) {
                init if BlockType::TableCell.accepts(init.block_type()) => init,
                _ => BlockInit::Paragraph,
            };
            let id = if index == 0 {
                self.retype(&previous, &init).map_err(Self::err_write)?;
                previous
            } else {
                self.mint_placed(None, Some(previous), init.block_type())?
            };
            if index > 0 {
                self.write_init(&id, &init).map_err(Self::err_write)?;
                self.tighten_in_cell(&id).map_err(Self::err_write)?;
            }
            let text = document::get_block_text(&self.doc, &id);
            write_runs(&text, Pos::<DocChar>::ZERO, &marked(block)).map_err(Self::err_write)?;
            previous = id;
        }
        Ok(())
    }

    /// Give a fresh paragraph the type `init` writes.
    fn retype(&self, id: &TreeID, init: &BlockInit) -> Result<(), document::WriteError> {
        let kind = init.block_type();
        if kind == BlockType::Paragraph {
            return Ok(());
        }
        let tree = document::blocks(&self.doc);
        let Some(node) = document::node_of(&tree, id) else {
            return Err(document::WriteError::Refused(
                document::RefusalCause::TreeRefusedBlock,
            ));
        };
        node.insert(document::NodeKey::Type, i64::from(kind.code()))?;
        self.write_init(id, init)
    }
}

/// Take the pictures out of the cells of `table`, in reading order.
fn pictures_of(table: &mut ClipTable) -> Vec<ClipPicture> {
    let mut pictures = Vec::new();
    for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
        if let ClipCell::Own(blocks) = cell {
            blocks.retain_mut(|block| match &mut block.kind {
                ClipKind::Picture(picture) => {
                    pictures.push(std::mem::take(&mut **picture));
                    false
                }
                _ => true,
            });
        }
    }
    pictures
}

/// The far corner of the merged cell anchored at `at`. Its column is the
/// last slot of the row that points left at it. Its row is the last slot of
/// the column that points up at it.
fn extent_of(table: &ClipTable, at: CellPos) -> CellPos {
    let slot = |row: usize, col: usize| table.rows.get(row).and_then(|cells| cells.cells.get(col));
    let (row, col) = (at.row.to_usize(), at.col.to_usize());
    let wide = (col + 1..)
        .take_while(|c| slot(row, *c) == Some(&ClipCell::Covered(ClipCover::Left)))
        .count();
    let deep = (row + 1..)
        .take_while(|r| slot(*r, col) == Some(&ClipCell::Covered(ClipCover::Above)))
        .count();
    CellPos::new(
        Pos::<Row>::from_usize(row + deep),
        Pos::<Col>::from_usize(col + wide),
    )
}

#[cfg(test)]
#[path = "table_paste_tests.rs"]
mod tests;
