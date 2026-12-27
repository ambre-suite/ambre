//! The wait for the page of the caret.
//!
//! The view holds the text of the pages near the canvas, and the caret may
//! stand on another one. A key that reads the text beside the caret waits
//! until that text is here (`PROSE-UI-696`).

use crate::logic::layout::run::LayoutVersion;
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{BlockId, ProseCommand};
use crate::ui::input::{ProseInput, ProseKey};
use crate::ui::state::{ProseUiState, SendResult, SyncHold};
use ambre_core::StepDirection;

/// Whether the input waits for the page of the caret.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PageWait {
    #[default]
    Idle,
    /// The page of `block` was asked for, with the layout `since` in force.
    Asked {
        block: BlockId,
        since: ambre_core::Seq<LayoutVersion>,
    },
    /// The page of this block is not waited for: a press came first.
    Left(BlockId),
}

impl ProseUiState {
    /// Whether the view holds the text the caret stands in.
    fn reads_caret(&self) -> bool {
        self.cursor
            .is_none_or(|caret| self.run_of(caret.block_id).is_some())
    }

    /// The text block that touches `block` in the flow, on one side. `None`
    /// when a table, a picture or a break stands there, or a block the view
    /// does not hold.
    pub(super) fn beside(&self, block: BlockId, direction: StepDirection) -> Option<BlockId> {
        let index = self.flow_index(&tree_id(block))?;
        let index = match direction {
            StepDirection::Forward => index.next(),
            StepDirection::Backward => index.prev()?,
        };
        let id = self.shaped.block(index)?.block_id;
        self.shaped.blocks.contains_key(&id).then(|| block_id(id))
    }

    /// Whether the input waits for the page of the caret. The wait ends with
    /// the page. It also ends with the layout that answers and does not hold
    /// the page, so it never lasts.
    pub(super) fn awaits_page(&self) -> bool {
        let PageWait::Asked { block, since } = self.page_wait else {
            return false;
        };
        let answered = self.syncs.is_empty() && self.layout_version > since;
        self.cursor.is_some_and(|caret| caret.block_id == block) && !answered && !self.reads_caret()
    }

    /// Ask for the page of the caret when `input` reads the text there and
    /// the view does not hold it (`PROSE-UI-696`).
    pub(super) fn ask_page(
        &mut self,
        input: &ProseInput,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        let Some(caret) = self.cursor else { return };
        if self.waiting() || self.reads_caret() || !self.reads_beside(input) {
            return;
        }
        let block = caret.block_id;
        let tried = match self.page_wait {
            PageWait::Idle => false,
            PageWait::Asked { block: asked, .. } | PageWait::Left(asked) => asked == block,
        };
        if tried || !send(ProseCommand::ShowBlock { block_id: block }).accepted() {
            return;
        }
        // The answer to the sync tells the layout made after the request.
        if send(ProseCommand::Sync { seen: self.seen }).accepted() {
            self.sent_seen = self.seen;
            self.syncs.push_back(SyncHold::Passes);
        }
        self.page_wait = PageWait::Asked {
            block,
            since: self.layout_version,
        };
    }

    /// Whether `input` is a key that reads the text beside the caret: a move,
    /// or a deletion with nothing selected. With the caret of a selection in a
    /// cell, every edit reads the table to tell a selection of cells from one
    /// of text (`PROSE-UI-698`).
    fn reads_beside(&self, input: &ProseInput) -> bool {
        let caret = self.cursor.filter(|caret| caret.anchor.is_some());
        let in_cell = caret.is_some_and(|caret| self.unloaded_seat(caret.block_id).is_some());
        let edits = matches!(
            input,
            ProseInput::Text(_)
                | ProseInput::Compose(_)
                | ProseInput::ComposeEnd(_)
                | ProseInput::Paste { .. }
                | ProseInput::Copy(_)
                | ProseInput::Format(_)
                | ProseInput::Key {
                    key: ProseKey::Backspace | ProseKey::Delete | ProseKey::Enter,
                    ..
                }
        );
        if in_cell && edits {
            return true;
        }
        let ProseInput::Key { key, .. } = input else {
            return false;
        };
        match key {
            ProseKey::Home
            | ProseKey::End
            | ProseKey::Left
            | ProseKey::Right
            | ProseKey::Up
            | ProseKey::Down
            | ProseKey::PageUp
            | ProseKey::PageDown => true,
            ProseKey::Backspace | ProseKey::Delete => {
                self.taken().is_none()
                    && self.selected_picture().is_none()
                    && self.delete_over_cells().is_none()
            }
            _ => false,
        }
    }

    /// Show the caret once its page is here, before the input held acts.
    pub(super) fn settle_page(&mut self) {
        if self.page_wait != PageWait::Idle && self.reads_caret() {
            self.page_wait = PageWait::Idle;
            self.reveal_caret();
        }
    }

    /// Stop the wait: a press came first. The text held lands where it was
    /// typed, and a key held that needs the page does nothing.
    pub(super) fn leave_page(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) {
        let PageWait::Asked { block, .. } = self.page_wait else {
            return;
        };
        if self.awaits_page() {
            self.page_wait = PageWait::Left(block);
            // The press that follows is the one the host asks about.
            let _ = self.replay(send);
        }
    }
}
