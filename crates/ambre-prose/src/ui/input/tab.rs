//! The Tab key: a tab in the text, a nesting step in a list, and the way
//! out of the page (`features/ambre-spec-prose-tabs.md section 4`).

use crate::message::{BlockType, ProseCommand};
use crate::ui::input::{ProseInput, ProseKey};
use crate::ui::state::{KindsShown, ProseUiState, SendResult};
use ambre_commands::ModifierKeys;
use ambre_core::Flags;
use ambre_draw::Consumed;

/// What the next Tab does: edit the page, or leave it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TabKey {
    /// Tab edits: a tab in a paragraph, a nesting step in a list.
    #[default]
    Edits,
    /// Escape came last, so Tab moves the focus out of the page and the page
    /// keeps no hold of it (`PROSE-UI-370`).
    Leaves,
}

impl ProseUiState {
    /// Tab, or Shift with Tab, at the caret. In a list item it indents or
    /// outdents the item (`PROSE-UI-368`, `PROSE-UI-369`). In any other
    /// block Tab types a tab (`PROSE-UI-367`), and Shift with Tab writes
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
        let kind = match self.kind_told.take() {
            Some((told, kind)) if told == block_id => kind,
            // The layout may show what the block was: ask, and act on the
            // answer (`PROSE-UI-503`).
            _ if self.kinds == KindsShown::Late => {
                if send(ProseCommand::ReadBlockKind { block_id }).accepted() {
                    self.queued.push_front(ProseInput::Key {
                        key: ProseKey::Tab,
                        mods,
                    });
                }
                return Consumed::Yes;
            }
            _ => self.block_layout(block_id).map(|b| b.block_type),
        };
        if kind == Some(BlockType::ListItem) {
            let _ = send(if outdent {
                ProseCommand::UnindentList { block_id }
            } else {
                ProseCommand::IndentList { block_id }
            });
            return Consumed::Yes;
        }
        if outdent {
            return Consumed::Yes;
        }
        let _ = self.type_into_menu("\t", send);
        Consumed::Yes
    }

    /// The block of the caret when it stands in a cell of a table.
    pub(super) fn caret_cell_block(&self) -> Option<crate::message::BlockId> {
        let block = self.cursor?.block_id;
        self.cell_place(block).map(|_| block)
    }
}
