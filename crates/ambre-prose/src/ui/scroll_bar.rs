//! The scroll bar of the canvas, published to the chrome
//! (`features/ambre-spec-prose-viewport.md section 2`, the scroll bar).
//!
//! The bar is a DOM element over the right edge of the canvas. This view
//! knows the column and the offset, so it places the thumb and publishes a
//! [`ScrollBar`]. The element hands a drag or a press back as one
//! [`BarJump`], and the view moves the offset from it. Nothing is written to
//! the document and nothing is sent (`PROSE-UI-404`).

use crate::message::Page;
use crate::ui::state::ProseUiState;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px, View};

/// The shortest thumb, in screen pixels. A long document keeps a thumb a
/// finger can hold (`PROSE-UI-400`).
pub const MIN_THUMB: Px<View> = Px::<View>::new(32.0);

/// Where the bar sits and what its thumb stands for, in pixels of the view
/// from the canvas's corner. The chrome moves it onto the page by the
/// canvas origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollBar {
    /// How wide the canvas is: the bar rests on its right edge.
    pub canvas_width: Px<View>,
    /// The track, the height of the canvas.
    pub track: Px<View>,
    /// Where the thumb starts, from the top of the track.
    pub thumb_top: Px<View>,
    /// How long the thumb is, never under [`MIN_THUMB`] unless the track is.
    pub thumb_length: Px<View>,
    /// The page at the top of the canvas, as the status bar counts it.
    pub page: Pos<Page>,
    /// The pages of the document.
    pub page_count: Len<Page>,
}

/// Which side of the thumb a press on the track fell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackSide {
    /// Above the thumb: the column moves up.
    Above,
    /// Below the thumb: the column moves down.
    Below,
}

/// What a press on the bar hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPress {
    /// The thumb, which the pointer then drags.
    Thumb,
    /// The track, on one side of the thumb.
    Track(TrackSide),
}

/// A move of the column the bar asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BarJump {
    /// The thumb's top dragged to this point of the track (`PROSE-UI-401`).
    Thumb(Px<View>),
    /// A press on the track: the next page toward it (`PROSE-UI-402`).
    Page(TrackSide),
}

impl ScrollBar {
    /// How far the thumb travels: the track less the thumb.
    #[must_use]
    pub fn travel(&self) -> Px<View> {
        (self.track - self.thumb_length).max(Px::<View>::ZERO)
    }

    /// What a press at `y` on the track hits.
    #[must_use]
    pub fn press_at(&self, y: Px<View>) -> BarPress {
        if y < self.thumb_top {
            BarPress::Track(TrackSide::Above)
        } else if y > self.thumb_top + self.thumb_length {
            BarPress::Track(TrackSide::Below)
        } else {
            BarPress::Thumb
        }
    }
}

impl ProseUiState {
    /// The scroll bar of the canvas, or `None` before a layout and while
    /// the column fits the canvas (`PROSE-UI-399`).
    ///
    /// The thumb takes the canvas share of the track, never under
    /// [`MIN_THUMB`]. Its top sits at the fraction of its travel the offset
    /// sits at in the scroll range (`PROSE-UI-400`).
    #[must_use]
    pub fn scroll_bar(&self) -> Option<ScrollBar> {
        let (column, viewport) = (&self.column, &self.viewport);
        let range = column.max_scroll(viewport);
        let track = viewport.height;
        if column.page_count.is_zero() || range <= Px::<Doc>::ZERO || track <= Px::<View>::ZERO {
            return None;
        }
        let thumb_length = (track * (viewport.visible_height() / column.total_height))
            .max(MIN_THUMB)
            .min(track);
        let travel = track - thumb_length;
        let thumb_top = travel * (viewport.scroll_y / range).clamp(0.0, 1.0);
        let page = column
            .visible_pages(viewport)
            .map_or(Pos::<Page>::ZERO, |pages| pages.start);
        Some(ScrollBar {
            canvas_width: viewport.width,
            track,
            thumb_top,
            thumb_length,
            page,
            page_count: column.page_count,
        })
    }

    /// Move the column where the bar asks. A drag asks for the offset that
    /// puts the thumb's top at its point (`PROSE-UI-401`). A press on the
    /// track asks for the next page toward it (`PROSE-UI-402`). Both are
    /// clamped (`PROSE-UI-025`).
    ///
    /// Only the vertical offset moves. The pages it reveals are asked for on
    /// the next frame, as after a scroll (`PROSE-UI-404`, `PROSE-UI-211`).
    pub fn scroll_bar_jump(&mut self, jump: BarJump) {
        let Some(bar) = self.scroll_bar() else {
            return;
        };
        let top = match jump {
            BarJump::Thumb(top) => top,
            BarJump::Page(side) => {
                self.turn_page(side);
                return;
            }
        };
        let travel = bar.travel();
        if travel <= Px::<View>::ZERO {
            return;
        }
        let asked = self.column.max_scroll(&self.viewport) * (top / travel).clamp(0.0, 1.0);
        let scrolled = self.column.clamp_scroll(&self.viewport, asked);
        // The Go chip sits where its tap landed, so the text moving from
        // under it closes it, as a scroll does.
        if scrolled != self.viewport.scroll_y {
            self.go_to = None;
        }
        self.viewport.scroll_y = scrolled;
    }

    /// Bring the top of the next page toward `side` to the top of the
    /// canvas (`PROSE-UI-402`). Above, a page whose top lies above the
    /// canvas is the next one: the reader sees its start first.
    fn turn_page(&mut self, side: TrackSide) {
        let Some((page, within)) = self.column.doc_y_to_page(self.viewport.scroll_y) else {
            return;
        };
        let target = match side {
            TrackSide::Below => page.next(),
            TrackSide::Above if within > Px::<Doc>::ZERO => page,
            TrackSide::Above => page.prev().unwrap_or(page),
        };
        let top = self.column.page_top_y(target);
        let scrolled = self.column.clamp_scroll(&self.viewport, top);
        if scrolled != self.viewport.scroll_y {
            self.go_to = None;
        }
        self.viewport.scroll_y = scrolled;
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "scroll_bar_tests.rs"]
mod tests;
