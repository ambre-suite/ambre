//! The block a menu press falls on. A picture and a table of contents have a
//! menu of their own, so the press goes to the block first
//! (`PROSE-UI-647`).

use ambre_core::{Point, Px, View};
use ambre_draw::Consumed;

use crate::message::BlockId;
use crate::ui::object::ObjectSelected;
use crate::ui::state::ProseUiState;

/// A block with a menu of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuBlock {
    Picture(BlockId),
    Contents,
}

impl ProseUiState {
    /// A secondary press at a canvas point. It selects the picture there, or
    /// puts the caret in the table of contents there, so the menu acts on what
    /// the user pointed at. Anywhere else it changes nothing.
    ///
    /// It starts no drag and no resize, which only a primary press ends.
    pub fn focus_block_at(&mut self, at: Point<Px<View>>) -> Consumed {
        let picture = match self.menu_block_at(at) {
            None => return Consumed::No,
            Some(MenuBlock::Picture(block)) => Some(block),
            Some(MenuBlock::Contents) => None,
        };
        if picture.is_some() && picture == self.picture_selected() {
            return Consumed::Yes;
        }
        if let Some(spot) = self.place_at(at) {
            self.set_caret(spot);
        }
        self.object_selected = picture.map(ObjectSelected::Picture);
        Consumed::Yes
    }

    /// The block with a menu of its own drawn under a canvas point.
    pub(crate) fn menu_block_at(&self, at: Point<Px<View>>) -> Option<MenuBlock> {
        if let Some((block, _)) = self.picture_at(at) {
            return Some(MenuBlock::Picture(block));
        }
        let (block, _) = self.place_at(at)?;
        let mut tables = self.tocs.iter();
        tables
            .any(|(id, _)| *id == block)
            .then_some(MenuBlock::Contents)
    }
}
