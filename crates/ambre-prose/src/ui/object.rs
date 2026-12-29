//! What a key does beside an object: a picture, a rule or a page break.
//!
//! An object holds no text, so Backspace after it and Delete before it have
//! no letter to take. The first press selects the object, and the second one
//! removes it (`features/ambre-spec-prose-text-editing.md section 3`).

use ambre_core::{Doc, Point, Px, Size, StepDirection, Surface};
use ambre_draw::{Consumed, DrawSurface};

use super::paint_marks::{BreakLine, kind_of, paint_break};
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{BlockId, BlockType, BreakKind, ProseCommand};
use crate::ui::picture_handles::PictureBox;
use crate::ui::state::{ProseUiState, SendResult};
use crate::ui::walk::{PageItem, PagePalette};

/// The room between a rule and the outline that says it is selected.
const RULE_ROOM: f64 = 4.0;

/// The object the next Delete or Backspace removes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ObjectSelected {
    Picture(BlockId),
    Rule(BlockId),
    /// A page break or a section break.
    Break(BlockId, BreakKind),
}

impl ObjectSelected {
    fn of(block: BlockId, kind: BlockType) -> Option<Self> {
        match kind {
            BlockType::Image => Some(Self::Picture(block)),
            BlockType::HRule => Some(Self::Rule(block)),
            BlockType::PageBreak | BlockType::SectionBreak => {
                Some(Self::Break(block, kind_of(kind)))
            }
            _ => None,
        }
    }

    pub(crate) fn block(self) -> BlockId {
        match self {
            Self::Picture(block) | Self::Rule(block) | Self::Break(block, _) => block,
        }
    }

    /// What a screen reader hears once it is selected (`PROSE-UI-704`).
    fn said(self) -> &'static str {
        match self {
            Self::Picture(_) => ambre_commands::tr!("Image selected"),
            Self::Rule(_) => ambre_commands::tr!("Separator selected"),
            Self::Break(_, BreakKind::Page) => ambre_commands::tr!("Page break selected"),
            Self::Break(_, BreakKind::Section) => ambre_commands::tr!("Section break selected"),
        }
    }
}

impl ProseUiState {
    /// The picture that is selected.
    pub(crate) fn picture_selected(&self) -> Option<BlockId> {
        match self.object_selected? {
            ObjectSelected::Picture(block) => Some(block),
            ObjectSelected::Rule(_) | ObjectSelected::Break(..) => None,
        }
    }

    /// The object `block` is, if it is one.
    pub(super) fn object_of(&self, block: BlockId) -> Option<ObjectSelected> {
        let found = self.shaped.block(self.flow_index(&tree_id(block))?)?;
        ObjectSelected::of(block, found.block_type)
    }

    /// The object that is selected, and what a screen reader hears of it.
    pub(super) fn object_announcement(&self) -> Option<(BlockId, String)> {
        let object = self.object_selected?;
        Some((object.block(), object.said().to_owned()))
    }

    /// The block a screen reader hears about: the object that is selected,
    /// else the block of the caret.
    #[must_use]
    pub fn announced_block(&self) -> Option<BlockId> {
        let object = self.object_selected.map(ObjectSelected::block);
        object.or_else(|| self.cursor.map(|caret| caret.block_id))
    }

    /// Backspace or Delete at the edge of the text `here`, with an object or a
    /// table on that side. `No` when a text or nothing stands there.
    pub(super) fn delete_beside(
        &mut self,
        here: BlockId,
        direction: StepDirection,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let Some((block, kind)) = self.block_beside(here, direction) else {
            return Consumed::No;
        };
        if kind == BlockType::SectionBreak {
            // The text joins the section before it and takes its page
            // (`PROSE-UI-769`).
            let _ = send(ProseCommand::DeleteBlock { block_id: block });
            return Consumed::Yes;
        }
        if let Some(object) = ObjectSelected::of(block, kind) {
            self.object_selected = Some(object);
            if let Some(frame) = self.object_box(block) {
                self.reveal_span((frame.origin.y, frame.origin.y + frame.size.height));
            }
            return Consumed::Yes;
        }
        if kind == BlockType::Table {
            self.enter_beside(here, direction, send);
            return Consumed::Yes;
        }
        Consumed::No
    }

    /// Put the caret in the cell nearest to the paragraph it leaves. An empty
    /// paragraph goes when a text stands on its other side. A table with no
    /// text beside it would leave no place to write (`PROSE-UI-687`).
    fn enter_beside(
        &mut self,
        here: BlockId,
        direction: StepDirection,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        let index = self.flow_index(&tree_id(here));
        let Some(cell) = index.and_then(|at| self.item_beside(at, direction, None)) else {
            return;
        };
        let (pos, other) = match direction {
            StepDirection::Backward => (self.block_len(cell).as_end(), StepDirection::Forward),
            StepDirection::Forward => (ambre_core::index::Pos::ZERO, StepDirection::Backward),
        };
        let empty = self.shown_text(here).is_some_and(|text| text.is_empty());
        if empty && self.beside(here, other).is_some() {
            let sent = send(ProseCommand::JoinBlock {
                block_id: here,
                pos: ambre_core::index::Pos::ZERO,
                side: direction,
            });
            if !sent.accepted() {
                return;
            }
        }
        self.set_caret((cell, pos));
        self.reveal_caret();
    }

    /// The block that touches `block` in the flow, on one side.
    pub(super) fn block_beside(
        &self,
        block: BlockId,
        direction: StepDirection,
    ) -> Option<(BlockId, BlockType)> {
        let index = self.flow_index(&tree_id(block))?;
        let index = match direction {
            StepDirection::Forward => index.next(),
            StepDirection::Backward => index.prev()?,
        };
        let found = self.shaped.block(index)?;
        Some((block_id(found.block_id), found.block_type))
    }

    /// The box of an object on the column, on its last page. A page break has
    /// no height.
    fn object_box(&self, block: BlockId) -> Option<PictureBox> {
        let page = self.block_layout(block)?.last_page();
        let (pieces, _) = self.pieces(page);
        let piece = pieces.into_iter().find(|piece| {
            let held = self.shaped.block(piece.index);
            held.is_some_and(|held| held.block_id == tree_id(block))
        })?;
        let corner = self.text_corner(page);
        Some(PictureBox {
            origin: Point::new(corner.x, corner.y + piece.fragment.top),
            size: Size::new(self.part(page).sheet.content_width, piece.fragment.height),
        })
    }

    /// Whether the page shows the words of a page break.
    pub(super) fn names_break(&self) -> bool {
        self.formatting_marks == ambre_client_core::FormattingMarks::Shown
            || matches!(self.object_selected, Some(ObjectSelected::Break(..)))
    }

    /// Draw what says a rule or a page break is selected (`PROSE-UI-704`). A
    /// rule wears an outline, and a break shows its line and its words.
    pub(super) fn paint_object_selected<S: DrawSurface>(
        &self,
        surface: &mut S,
        palette: &PagePalette,
    ) {
        let Some(object) = self.object_selected else {
            return;
        };
        let Some(frame) = self.object_box(object.block()) else {
            return;
        };
        let rect = frame.rect();
        match object {
            // Its handles are drawn apart (`PROSE-UI-241`).
            ObjectSelected::Picture(_) => {}
            ObjectSelected::Rule(_) => {
                let around = rect.inflate(RULE_ROOM, RULE_ROOM);
                surface.stroke_rect(around, palette.accent, Px::<Surface>::new(1.0));
            }
            ObjectSelected::Break(_, kind) => {
                let at = BreakLine {
                    onto: ambre_draw::Affine::IDENTITY,
                    x0: rect.x0,
                    x1: rect.x1,
                    y: rect.y0,
                    kind,
                };
                let label = self.break_label.as_ref().map(|labels| labels.of(at.kind));
                paint_break(surface, palette.accent, at, label);
            }
        }
    }
}

/// A rule as the page draws it: one line across the column, in the middle of
/// its fragment at `y` (`PROSE-UI-703`).
pub(super) fn rule_item((left, right): (f64, f64), y: f64, height: Px<Doc>) -> PageItem {
    PageItem::Rule {
        x0: Px::<Surface>::new(left),
        x1: Px::<Surface>::new(right),
        y: Px::<Surface>::new(y + f64::from(height.get()) / 2.0),
    }
}
