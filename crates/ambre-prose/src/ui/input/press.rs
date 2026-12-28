//! A press on the canvas: a caret, a word, a paragraph or an extension, by
//! how many presses landed in place (`features/ambre-spec-prose-selection.md
//! section 2`).

use crate::message::DocChar;
use crate::message::{BlockInit, ProseCommand};
use crate::ui::caret::SelectUnit;
use crate::ui::object::ObjectSelected;
use crate::ui::state::{BlockWait, ProseUiState, SendResult};
use ambre_commands::SelectionMode;
use ambre_core::index::Pos;
use ambre_core::{FracMs, Instant, PageLoad, Point, Px, TimeSpan, View};
use ambre_draw::Consumed;

/// Two presses closer than this in time, and in place, count as one gesture.
pub const MULTI_PRESS_WINDOW: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(500.0);

/// How far a second press may land from the first and still be in place.
const MULTI_PRESS: Px<View> = Px::<View>::new(4.0);

/// The last press, to count a second and a third one in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Press {
    at: Point<Px<View>>,
    pressed_at: Instant<PageLoad>,
    clicks: Clicks,
    /// The caret before the first press of the run, which a band entered by
    /// the second one goes back to (`PROSE-UI-604`).
    before: Option<crate::message::CursorPosition>,
}

/// Where a press stands in a run of presses in one place. A fourth press
/// starts the run again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Clicks {
    /// A press alone: it places the caret.
    Single,
    /// The second press: it selects a word.
    Double,
    /// The third press: it selects a paragraph.
    Triple,
}

impl Clicks {
    /// The press after this one in the same run.
    fn next(self) -> Self {
        match self {
            Self::Single => Self::Double,
            Self::Double => Self::Triple,
            Self::Triple => Self::Single,
        }
    }
}

impl ProseUiState {
    /// A press on the canvas: a caret, a word, a paragraph or an extension,
    /// by how many presses landed in place and by Shift.
    ///
    /// It shapes nothing and scrolls nothing: what it resolved is on screen
    /// already (`PROSE-UI-157`). A layout with no page resolves nowhere and
    /// the caret stays (`PROSE-UI-156`).
    pub(super) fn press(
        &mut self,
        at: Point<Px<View>>,
        mode: SelectionMode,
        now: Instant<PageLoad>,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let layout = &self.shaped.layout;
        if layout.page_count.is_zero() {
            return Consumed::No;
        }
        if self.shaped.block_count().is_zero() {
            // Nothing to hit: the block comes through the command path, and
            // the caret goes to it once a layout carries it (`PROSE-UI-072`).
            let command = ProseCommand::InsertBlock {
                parent_id: None,
                after_id: None,
                init: BlockInit::Paragraph,
                style_id: None,
            };
            if send(command).accepted() {
                self.awaiting_block = BlockWait::Awaiting;
            }
            return Consumed::Yes;
        }
        // A press on a handle of the selected picture starts its resize, and
        // moves no caret (`PROSE-UI-244`).
        if self.press_handle(at).is_yes() {
            return Consumed::Yes;
        }
        // A press on the handle of a table selects the table, and moves no
        // caret (`PROSE-FEAT-446`).
        if self.press_table_handle(at).is_yes() {
            return Consumed::Yes;
        }
        // A press on the box of a checklist item ticks it, and moves no
        // caret (`PROSE-UI-570`).
        if mode == SelectionMode::Move && self.press_box(at, send).is_yes() {
            return Consumed::Yes;
        }
        // A press on a picture that failed for good asks for it again, and
        // moves no caret (`PROSE-UI-145`). It selects that picture too, so a
        // key can remove it. One on any other picture selects it, and places
        // the caret as before (`PROSE-UI-241`).
        let picture = self.picture_at(at);
        if let Some((block_id, crate::ui::picture_handles::PictureFailed::Failed)) = picture {
            send(ProseCommand::RetryImageLoad { block_id });
            self.object_selected = Some(ObjectSelected::Picture(block_id));
            return Consumed::Yes;
        }
        self.object_selected = picture.map(|(block, _)| ObjectSelected::Picture(block));
        self.whole = crate::ui::input::clipboard::Whole::No;
        // A press outside every sheet leaves nothing in focus and writes
        // nothing. The context panel then shows the page (`PROSE-UI-327`,
        // `PROSE-UI-328`).
        if !self.column.on_sheet(&self.viewport, at) {
            self.cursor = None;
            self.last_press = None;
            return Consumed::Yes;
        }
        let Some(spot) = self.place_at(at) else {
            return Consumed::No;
        };
        let clicks = match self.last_press {
            Some(last)
                if now - last.pressed_at <= MULTI_PRESS_WINDOW
                    && (at.x - last.at.x).abs() <= MULTI_PRESS
                    && (at.y - last.at.y).abs() <= MULTI_PRESS =>
            {
                last.clicks.next()
            }
            _ => Clicks::Single,
        };
        let before = match (clicks, self.last_press) {
            (Clicks::Double | Clicks::Triple, Some(last)) => last.before,
            _ => self.cursor,
        };
        self.last_press = Some(Press {
            before,
            at,
            pressed_at: now,
            clicks,
        });
        let margin = self.margin_at(at);
        // A caret in a header or a footer shows on the page it was placed
        // on, since every page draws the band (`PROSE-UI-033`).
        if self.is_band(spot.0) {
            self.band.page = self.page_under(at);
        }
        let anchor = self
            .cursor
            .as_ref()
            .map_or(spot, |c| c.anchor.unwrap_or((c.block_id, c.offset)));
        match clicks {
            Clicks::Single if mode == SelectionMode::Extend && self.joins(anchor, spot) => {
                self.start_drag(anchor);
                self.update_drag(at);
                // The range is what the next key takes (`PROSE-UI-509`).
                self.object_selected = None;
            }
            Clicks::Single => {
                // A plain press collapses the selection (`PROSE-UI-154`).
                self.set_caret(spot);
                self.start_drag(spot);
            }
            Clicks::Double | Clicks::Triple if margin.is_some() => {
                // A second press in the margin of a page puts the caret in
                // its header or its footer (`PROSE-UI-620`).
                if let (Clicks::Double, Some((side, page))) = (clicks, margin) {
                    self.cursor = before.filter(|c| !self.is_band(c.block_id)).or(self.cursor);
                    self.enter_band(side, Some(page), send);
                }
            }
            Clicks::Double | Clicks::Triple => {
                let unit = if clicks == Clicks::Double {
                    SelectUnit::Word
                } else {
                    SelectUnit::Paragraph
                };
                self.select_around(spot, unit);
                self.lay_on_pointer(send);
            }
        }
        Consumed::Yes
    }

    /// A layout was taken: a caret a press asked a block for goes to the
    /// first one now (`PROSE-UI-072`).
    pub(crate) fn settle_awaited_block(&mut self) {
        if self.awaiting_block == BlockWait::Idle {
            return;
        }
        let first = self
            .shaped
            .window_blocks()
            .find(|(_, block)| self.shaped.blocks.contains_key(&block.block_id))
            .map(|(_, block)| crate::logic::outcome::block_id(block.block_id));
        if let Some(block) = first {
            self.awaiting_block = BlockWait::Idle;
            self.set_caret((block, Pos::<DocChar>::ZERO));
        }
    }
}
