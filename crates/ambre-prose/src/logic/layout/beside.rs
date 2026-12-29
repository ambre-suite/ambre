//! Text beside a picture (`features/ambre-spec-prose-images.md section 3`).
//!
//! A picture that takes text beside it opens a room. The text after it starts
//! at its top, each line shortened by the picture until a line starts below
//! it. The room is counted from the top of the picture and names no page, so
//! pass 1 breaks the lines before pass 2 places them. Pass 2 then keeps the
//! picture and the lines beside it on one page (`PROSE-FEAT-539`).

use super::effective::EffectiveStyle;
use super::gap::Spaces;
use super::measure::BlockLine;
use super::place::{MeasuredBlock, NoteCall};
use crate::message::{BlockType, KeepTogether, KeepWithNext};
use ambre_core::index::Len;
use ambre_core::{Doc, PrintLength, Pt, Px};
use ambre_draw::{Layout, ParleyBrush};

/// The narrowest line set beside a picture: 4 cm (`PROSE-FEAT-538`).
const LEAST_LINE: PrintLength<Pt> = PrintLength::<Pt>::new(113.4);

/// The side of the column a picture stands at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureSide {
    Left,
    Right,
}

/// The room a picture takes from lines.
///
/// On a picture, it is what the text after it leaves, from the top of the
/// picture and from the edge of the page's content. On a text, it is what the
/// lines of that text leave, from its own top and its own edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BesideRoom {
    pub side: PictureSide,
    /// The width the picture and its distance take.
    pub taken: Px<Doc>,
    /// A line that starts above this height is shortened.
    pub until: Px<Doc>,
}

impl BesideRoom {
    /// The room a picture opens: its box from `x` in `content` of a width
    /// `column`, `height` tall with its caption. `None` when the lines beside
    /// it would be too short (`PROSE-FEAT-538`).
    pub(super) fn opened(
        side: PictureSide,
        (x, width, height): (Px<Doc>, Px<Doc>, Px<Doc>),
        distance: Px<Doc>,
        (column, content): (Px<Doc>, Px<Doc>),
    ) -> Option<Self> {
        let drawn = width > Px::ZERO && height > Px::ZERO;
        (drawn && column - width - distance >= LEAST_LINE.to_doc_px()).then_some(Self {
            side,
            taken: distance
                + match side {
                    PictureSide::Left => x + width,
                    PictureSide::Right => content - x,
                },
            until: height + distance,
        })
    }

    /// How much shorter the line that starts `y` down is.
    pub(super) fn narrows(self, y: Px<Doc>) -> Px<Doc> {
        if y < self.until { self.taken } else { Px::ZERO }
    }

    /// How far to the right the line that starts `y` down starts.
    pub(super) fn inset(self, y: Px<Doc>) -> Px<Doc> {
        match self.side {
            PictureSide::Left => self.narrows(y),
            PictureSide::Right => Px::ZERO,
        }
    }

    /// The room left to a text that starts `down` lower, `None` below it.
    pub(crate) fn below(self, down: Px<Doc>) -> Option<Self> {
        (down < self.until).then(|| Self {
            until: self.until - down,
            ..self
        })
    }

    /// The room `style` leaves out of its own lines. Its indents count in
    /// what the picture takes, except those of a list item, whose marker
    /// hangs to the left of its text. `None` when its lines would be too
    /// short, or when the text holds a shape of its own.
    fn for_text(self, style: &EffectiveStyle, block: BlockType, content: Px<Doc>) -> Option<Self> {
        if style.drop_cap.is_some() {
            return None;
        }
        let own = match self.side {
            PictureSide::Left if block == BlockType::ListItem => Px::ZERO,
            PictureSide::Left => style.indent_left + style.indent_first.min(Px::ZERO),
            PictureSide::Right => style.indent_right,
        };
        let taken = (self.taken - own).max(Px::ZERO);
        (style.text_width(content) - taken >= LEAST_LINE.to_doc_px())
            .then_some(Self { taken, ..self })
    }
}

/// Break the lines of `layout` to `width`, each one that starts beside the
/// picture shortened by `room` (`PROSE-FEAT-537`).
pub(super) fn break_beside(layout: &mut Layout<ParleyBrush>, width: Px<Doc>, room: BesideRoom) {
    let mut breaker = layout.break_lines();
    loop {
        #[expect(clippy::cast_possible_truncation, reason = "a height of a page or so")]
        let y = Px::<Doc>::new(breaker.committed_y() as f32);
        let state = breaker.state_mut();
        state.set_layout_max_advance(width.get());
        state.set_line_x(room.inset(y).get());
        state.set_line_max_advance((width - room.narrows(y)).get());
        if breaker.break_next().is_none() {
            break;
        }
    }
    breaker.finish();
}

/// Whether a block of this type may stand beside a picture. Any other starts
/// below it.
fn runs(block_type: BlockType) -> bool {
    matches!(
        block_type,
        BlockType::Paragraph | BlockType::Heading | BlockType::ListItem
    )
}

/// The room open at one point of the walk of pass 1.
#[derive(Clone, Copy, Debug)]
pub(super) struct Running {
    room: BesideRoom,
    /// The next free height, from the top of the picture.
    y: Px<Doc>,
    /// The spaces of the text before, `None` at the first text.
    pending: Option<Spaces>,
}

impl Running {
    /// The room left to a text of this style, the next of the flow.
    pub(super) fn room_for(
        self,
        block_type: BlockType,
        style: &EffectiveStyle,
        content: Px<Doc>,
    ) -> Option<BesideRoom> {
        if !runs(block_type) {
            return None;
        }
        self.room
            .below(self.top_of(Spaces::of_style(style)))?
            .for_text(style, block_type, content)
    }

    fn top_of(self, next: Spaces) -> Px<Doc> {
        self.pending
            .map_or(Px::ZERO, |before| self.y + before.gap(next))
    }

    /// The room open after `block`, the next of the flow. In a flow the notes
    /// of a text stand under it at the whole width, so they close the room.
    pub(super) fn after(
        open: Option<Self>,
        block: &MeasuredBlock,
        notes: NotesPlace,
    ) -> Option<Self> {
        if block.opens_beside() {
            return Some(Self {
                room: block.beside?,
                y: Px::ZERO,
                pending: None,
            });
        }
        let open = open?;
        block.beside?;
        if notes == NotesPlace::UnderText && !block.notes.is_empty() {
            return None;
        }
        Some(Self {
            y: open.top_of(Spaces::of(block)) + block.height,
            pending: Some(Spaces::of(block)),
            ..open
        })
    }
}

/// Where the notes a text calls are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum NotesPlace {
    /// At the foot of the page.
    #[default]
    Foot,
    /// Under the text itself, in a flow (`PROSE-UI-362`).
    UnderText,
}

/// A picture placed with text beside it, while a block may still stand beside
/// it or has to start below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opened {
    /// The top of the picture, from the top of its page or its flow.
    top: Px<Doc>,
    bottom: Px<Doc>,
    /// The trailing margin of the picture.
    after: Px<Doc>,
}

impl Opened {
    /// The picture `block` placed at `top`, when it takes text beside it.
    pub(super) fn by(block: &MeasuredBlock, top: Px<Doc>) -> Option<Self> {
        block.opens_beside().then(|| Self {
            top,
            bottom: top + block.height,
            after: block.space_after,
        })
    }

    /// The foot of the picture, its caption included.
    pub(crate) fn bottom(self) -> Px<Doc> {
        self.bottom
    }

    /// The gap over `block` when the next free height is `y`. The first text
    /// beside the picture has none. A block that stands under it starts at
    /// the foot of the picture.
    pub(super) fn gap(self, y: Px<Doc>, pending: Spaces, block: &MeasuredBlock) -> Px<Doc> {
        let first = y <= self.top;
        let plain = pending.gap(Spaces::of(block));
        if block.runs_beside() {
            return if first { Px::ZERO } else { plain };
        }
        let under = self.bottom + self.after.max(block.space_before) - y;
        if first { under } else { plain.max(under) }
    }
}

/// What a picture and the text beside it need on one page.
pub(super) struct Group<'a> {
    pub(super) height: Px<Doc>,
    /// The notes the lines beside it call.
    pub(super) notes: Vec<&'a NoteCall>,
}

/// The room the picture that opens `blocks` needs with the lines beside it.
/// No line shortened for it goes to a page without it (`PROSE-FEAT-539`).
/// `None` for a block that opens no room.
pub(super) fn group_at(blocks: &[MeasuredBlock]) -> Option<Group<'_>> {
    let mut rest = blocks.iter();
    let picture = rest.next().filter(|block| block.opens_beside())?;
    let mut group = Group {
        height: picture.height,
        notes: Vec::new(),
    };
    let mut y = Px::<Doc>::ZERO;
    let mut pending: Option<Spaces> = None;
    let mut keeps = false;
    for block in rest {
        let top = pending.map_or(Px::ZERO, |before| y + before.gap(Spaces::of(block)));
        let Some(room) = block.beside.filter(|_| block.runs_beside()) else {
            // A heading beside the picture takes the first lines after it.
            if keeps && !block.block_type.ends_page() {
                let wanted = block.min_lines_at_break().min(block.line_count());
                let first = top + block.height_of_first(wanted) - block.overhang;
                group.height = group.height.max(first);
            }
            break;
        };
        let cut = cut_after(block, room);
        group.height = group
            .height
            .max(top + block.height_of_first(cut) - block.overhang);
        group
            .notes
            .extend(block.notes.iter().filter(|note| note.line < cut.as_end()));
        if cut < block.line_count() {
            break;
        }
        keeps = block.keep_with_next == KeepWithNext::WithNext
            || block.block_type == BlockType::Heading;
        y = top + block.height;
        pending = Some(Spaces::of(block));
    }
    Some(group)
}

/// The first lines of `block` that hold every line beside the picture, and
/// after which a page may end.
fn cut_after(block: &MeasuredBlock, room: BesideRoom) -> Len<BlockLine> {
    let total = block.line_count();
    if !block.splittable() || block.keep_together == KeepTogether::Together {
        return total;
    }
    let tops = block.metrics.iter().flat_map(|metrics| {
        let lines = metrics.line_tops.len().saturating_sub(1);
        metrics.line_tops.iter().take(lines)
    });
    let shortened = Len::<BlockLine>::of(tops.filter(|top| **top < room.until).count());
    let least = block.min_lines_at_break();
    let cut = shortened.max(least);
    if cut + least > total { total } else { cut }
}

/// The tests of the `beside` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "beside_tests.rs"]
mod tests;
