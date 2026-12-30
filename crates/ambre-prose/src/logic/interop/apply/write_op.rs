//! The write of one operation of an import, and the properties of the block
//! it mints. The slices of [`ProseState::write_ops`] call it once per
//! operation, uncommitted, so one undo takes the file back (`PROSE-IO-051`).

use super::build::{ImportOp, Op, Parent};
use super::write::ImportWriter;
use crate::logic::ProseState;
use crate::logic::document;
use crate::logic::outcome::ProseOutcome;
use crate::logic::tables::Grid;
use crate::logic::text::write_runs;
use crate::message::{BlockInit, DocChar};
use ambre_bus::app::grid::Row;
use ambre_core::index::{Len, Pos};
use loro::TreeID;

impl ProseState {
    /// Write one operation, uncommitted, after what `writer` wrote last.
    pub(super) fn write_op(
        &mut self,
        writer: &mut ImportWriter,
        op: &ImportOp,
    ) -> Result<(), ProseOutcome> {
        let ImportWriter {
            minted,
            grids,
            last,
            roots,
            sections,
            blank,
            styles,
            ..
        } = writer;
        // A file that gives its page states the spacing of each paragraph
        // itself, so the empty paragraph carries none (`PROSE-IO-158`).
        // A cell of such a file stores the space the file gives it alone.
        let states_spacing = blank.is_some() && styles.page.is_some();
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
                drop_cap,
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
                && let Err(e) = self
                    .write_block_style(&first, style)
                    .and_then(|()| self.loosen(&first))
            {
                return Err(Self::err_write(e));
            }
            if let Err(e) = self.write_tab_stops(&first, tabs) {
                return Err(Self::err_write(e));
            }
            if let Err(e) = self.write_drop_cap(&first, drop_cap.as_ref()) {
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
                drop_cap,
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
                if let Err(e) = self.write_drop_cap(&id, drop_cap.as_ref()) {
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
                if style.is_none()
                    && !states_spacing
                    && let Err(e) = self.tighten_in_cell(&id)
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
                fills,
                headers,
                place,
                ..
            } => {
                let space = if states_spacing {
                    None
                } else {
                    self.tight_space()
                };
                let id = self.mint_table_spaced(parent_id, after, (*rows, *cols), space)?;
                if *headers != Len::<Row>::ZERO
                    && let Err(e) = self.write_header_rows(&id, *headers)
                {
                    return Err(Self::err_write(e));
                }
                if *place != crate::message::TablePlace::Left
                    && let Err(e) = self.write_table_place(&id, *place)
                {
                    return Err(Self::err_write(e));
                }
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
                    // A row keeps its height (`PROSE-IO-171`).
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
                        if *whole == ambre_prose_form::RowSplit::Splits {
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
                    // Each edge lands with its width, its line and its
                    // colour; Word's automatic colour is black
                    // (`PROSE-IO-180`).
                    for (cells, row_borders) in grid.cells.iter().zip(borders) {
                        for (cell, border) in cells.iter().zip(row_borders) {
                            let Some(border) = border else { continue };
                            let edges = [
                                (document::Side::Top, border.top),
                                (document::Side::Left, border.left),
                                (document::Side::Bottom, border.bottom),
                                (document::Side::Right, border.right),
                            ];
                            for (side, edge) in edges {
                                let edge = edge.map(|edge| crate::message::CellEdge {
                                    width: edge.width,
                                    line: edge.line,
                                    colour: edge.color.unwrap_or(ambre_core::Rgb::from_bits(0)),
                                });
                                if let Err(e) = self.write_edges(cell, &[side], edge) {
                                    return Err(Self::err_write(e));
                                }
                            }
                        }
                    }
                    // Each fill lands as the cell's own (`PROSE-IO-186`).
                    let tree = document::blocks(&self.doc);
                    for (cells, row_fills) in grid.cells.iter().zip(fills) {
                        for (cell, fill) in cells.iter().zip(row_fills) {
                            let Some(fill) = fill else { continue };
                            let Some(attrs) =
                                document::node_of(&tree, cell).and_then(|n| document::attrs_at(&n))
                            else {
                                continue;
                            };
                            if let Err(e) =
                                attrs.insert(document::AttrKey::CellBg, fill.to_string())
                            {
                                return Err(Self::err_write(e));
                            }
                        }
                    }
                    grids.insert(Pos::<Op>::from_usize(minted.len()), grid);
                }
                id
            }
            ImportOp::Section { section, .. } => {
                let id =
                    self.mint_placed(parent_id, after, crate::message::BlockType::SectionBreak)?;
                let refused = document::WriteError::Refused(document::RefusalCause::AttrMapRefused);
                let node = document::node_of(&document::blocks(&self.doc), &id)
                    .ok_or_else(|| Self::err_write(refused))?;
                // The settings of the file wait for its last block, and the
                // break holds the page of the document until then.
                let page = self.page_format();
                let space = self.tight_space();
                if let Err(e) = document::section::open_section(&self.doc, &node, page, space) {
                    return Err(Self::err_write(e));
                }
                sections.push((id, section.as_ref().clone()));
                id
            }
            ImportOp::Image {
                address,
                alt,
                caption,
                size,
                align,
                wrap,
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
                    (*align, *wrap),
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
    pub(super) fn write_own_paragraph(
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

    /// Write the drop cap an imported block carries, every field of it
    /// (`features/ambre-spec-prose-drop-caps.md section 3`).
    fn write_drop_cap(
        &self,
        id: &TreeID,
        cap: Option<&crate::message::DropCap>,
    ) -> Result<(), document::WriteError> {
        let Some(cap) = cap else {
            return Ok(());
        };
        let tree = document::blocks(&self.doc);
        let node = document::node_of(&tree, id).ok_or(document::WriteError::Refused(
            document::RefusalCause::BlockVanished,
        ))?;
        document::write_drop_cap(&node, &document::drop_cap_edit_of(cap)).map(|_| ())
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
