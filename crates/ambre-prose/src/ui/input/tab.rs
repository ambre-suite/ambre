//! The Tab key (`features/ambre-spec-prose-tabs.md section 4`). It types a
//! tab in the text, nests an item of a list and goes to the next cell of a
//! table. After Escape it leaves the page.

use crate::logic::outcome::block_id as id_of;
use crate::message::{BlockId, BlockSeat, BlockType, DocChar, ProseCommand};
use crate::ui::input::{ProseInput, ProseKey};
use crate::ui::state::{KindsShown, ProseUiState, SendResult};
use ambre_commands::ModifierKeys;
use ambre_core::index::Pos;
use ambre_core::{Flags, StepDirection};
use ambre_draw::Consumed;

/// What the next Tab does: edit the page, or leave it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TabKey {
    /// Tab edits: a tab in a paragraph, a nesting step in a list, a step in
    /// a table.
    #[default]
    Edits,
    /// Escape came last, so Tab moves the focus out of the page and the page
    /// keeps no hold of it (`PROSE-UI-370`).
    Leaves,
}

impl ProseUiState {
    /// Tab, or Shift with Tab, at the caret. In a list item it indents or
    /// outdents the item (`PROSE-UI-368`, `PROSE-UI-369`). In any other
    /// block of a cell it goes to the next cell or the previous one
    /// (`PROSE-UI-567`, `PROSE-UI-568`, `PROSE-UI-572`). Elsewhere Tab types a tab (`PROSE-UI-367`), and Shift with Tab writes
    /// nothing (`PROSE-UI-371`). Ctrl with Tab types a tab in a cell, as
    /// Word binds it, and stays the browser's key elsewhere
    /// (`PROSE-FEAT-430`).
    pub(super) fn tab(
        &mut self,
        mods: Flags<ModifierKeys>,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let Some(cursor) = self.cursor else {
            return Consumed::No;
        };
        let outdent = mods.contains(ModifierKeys::SHIFT);
        let block_id = cursor.block_id;
        if mods.contains(ModifierKeys::PRIMARY) {
            if outdent || self.caret_cell_block().is_none() {
                return Consumed::No;
            }
            let _ = self.type_into_menu("\t", send);
            return Consumed::Yes;
        }
        let seat = match self.kind_told.take() {
            Some((told, seat)) if told == block_id => seat,
            // The layout may show what the block was, and names no kind for
            // one in a cell. Ask, and act on the answer (`PROSE-UI-503`).
            _ if self.kinds == KindsShown::Late || self.caret_cell_block().is_some() => {
                if send(ProseCommand::ReadBlockKind { block_id }).accepted() {
                    self.queued.push_front(ProseInput::Key {
                        key: ProseKey::Tab,
                        mods,
                    });
                }
                return Consumed::Yes;
            }
            _ => BlockSeat {
                kind: self.block_layout(block_id).map(|b| b.block_type),
                cell: None,
            },
        };
        if seat.kind == Some(BlockType::ListItem) {
            let _ = send(if outdent {
                ProseCommand::UnindentList { block_id }
            } else {
                ProseCommand::IndentList { block_id }
            });
            return Consumed::Yes;
        }
        if let Some(cell_id) = seat.cell {
            let _ = send(ProseCommand::StepTableCell {
                cell_id,
                direction: if outdent {
                    StepDirection::Backward
                } else {
                    StepDirection::Forward
                },
            });
            return Consumed::Yes;
        }
        if outdent {
            return Consumed::Yes;
        }
        let _ = self.type_into_menu("\t", send);
        Consumed::Yes
    }

    /// The caret enters the cell whose first text block is `first`. The text
    /// the cell shows is selected, and an empty cell takes a plain caret
    /// (`PROSE-UI-569`).
    pub(in crate::ui) fn enter_cell(&mut self, first: BlockId) {
        let start = (first, Pos::<DocChar>::ZERO);
        let last = self
            .cell_place(first)
            .and_then(|(_, table, cell, _)| table.cells.get(cell)?.blocks.iter().last())
            .map_or(first, |(block, _, _)| id_of(*block));
        let end = (last, self.block_len(last).as_end());
        self.set_caret(end);
        if let Some(cursor) = self.cursor.as_mut()
            && end != start
        {
            cursor.anchor = Some(start);
        }
        self.reveal_caret();
    }

    /// The block of the caret when it stands in a cell of a table.
    pub(super) fn caret_cell_block(&self) -> Option<BlockId> {
        let block = self.cursor?.block_id;
        self.cell_place(block).map(|_| block)
    }
}
