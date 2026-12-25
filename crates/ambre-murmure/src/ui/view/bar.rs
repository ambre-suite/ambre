//! The bar of the main actions of a message (the Murmure message list spec,
//! section 3). This holds the row it lies over, and when it shows and leaves.
//!
//! The page draws the bar. The view names the row under the pointer, or the
//! focused one, and hands over a change alone. No paint runs for it.

use super::state::ListsRevision;
use super::{Drag, MurmureView, on_screen};
use crate::Region;
use crate::ui::commands::{MessageTarget, bar_actions};
use crate::ui::paint::{EDGE, PaintedRow};
use ambre_bus::Instant;
use ambre_core::id::{Id, Message};
use ambre_core::{FracMs, PageLoad, Point, Px, Seq, TimeSpan, View};

/// The height of the bar, as the stylesheet sets it.
pub const BAR_TALL: Px<View> = Px::<View>::new(28.0);

/// How long the pointer stays still over a row before its bar shows. A
/// pointer on its way to a link of the line above meets no bar.
const REST: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(120.0);

/// A bar the view hands the page.
#[derive(Debug, Clone, PartialEq)]
pub struct RowBar {
    /// The region the message shows in.
    pub region: Region,
    /// The message its actions act on.
    pub target: MessageTarget,
    /// Its top right corner, in the pixels of the region's canvas.
    pub corner: Point<Px<View>>,
}

ambre_core::define_flag! {
    /// Whether the pointer is still over a region or the bar on it.
    pub enum Pointing {
        /// It is.
        Over,
        /// It is elsewhere on the page, or out of the window.
        Left,
    }
}

/// What the bar follows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Follows {
    /// Nothing: the pointer is away, or a finger holds the list.
    #[default]
    Nothing,
    /// The row under this point of the list.
    Pointer(Point<Px<View>>),
    /// The row that holds the focus.
    Focus,
}

/// Where a bar would lie, and the paint that placed its row.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    row: PaintedRow,
    corner: Point<Px<View>>,
    revision: Seq<ListsRevision>,
}

/// Where the bar stands.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Standing {
    /// No bar shows. The rest runs since then, once a frame saw it.
    Waits(Option<Instant<PageLoad>>),
    /// The bar of this message shows there, `None` for a row that offers no
    /// main action.
    Shown(Place, Option<Id<Message>>),
}

/// The bar of a region, as its view follows it.
#[derive(Debug, Clone, Copy)]
pub(super) struct BarFollow {
    follows: Follows,
    standing: Standing,
}

impl Default for BarFollow {
    fn default() -> Self {
        Self {
            follows: Follows::Nothing,
            standing: Standing::Waits(None),
        }
    }
}

/// The top of the bar over `row`, in a list `tall` pixels tall. Its foot
/// meets the top of the body, so it covers no text of its message. With no
/// room there, it hangs under the row. `None` when neither place shows.
fn bar_top(row: PaintedRow, tall: Px<View>) -> Option<Px<View>> {
    [row.body - BAR_TALL, row.bounds.bottom]
        .into_iter()
        .find(|&top| top >= Px::<View>::ZERO && top + BAR_TALL <= tall)
}

impl MurmureView {
    /// The pointer moved to `at`, in the list. Before the bar shows, the rest
    /// starts again.
    pub(super) fn bar_points(&mut self, at: Point<Px<View>>) {
        self.bar.follows = Follows::Pointer(at);
        if matches!(self.bar.standing, Standing::Waits(_)) {
            self.bar.standing = Standing::Waits(None);
        }
    }

    /// The focus moved to a row: the bar goes there.
    pub(super) fn bar_focuses(&mut self) {
        self.bar_waits();
        self.bar.follows = Follows::Focus;
    }

    /// The list left what the bar followed: it shows no bar until a pointer
    /// or the focus comes back.
    pub(super) fn bar_leaves(&mut self) {
        self.bar_waits();
        self.bar.follows = Follows::Nothing;
    }

    /// The list moves: the bar goes away now, and waits for a rest.
    pub(super) fn bar_waits(&mut self) {
        if matches!(self.bar.standing, Standing::Shown(_, Some(_))) {
            (self.reads.show_row_bar)(self.region, None);
        }
        self.bar.standing = Standing::Waits(None);
    }

    /// Where the bar lies over the row it follows, from the last paint.
    fn bar_place(&self) -> Option<Place> {
        let painted = self.last.as_ref()?;
        let row = match self.bar.follows {
            Follows::Pointer(at) if !self.on_jump(on_screen(at)) && !self.in_composer(at.y) => {
                painted.rows.iter().find(|row| row.bounds.holds(at.y))
            }
            Follows::Focus if !self.composer.focused() => {
                let focus = painted.focus?;
                painted.rows.iter().find(|row| row.bounds == focus)
            }
            _ => None,
        };
        let row = *row.filter(|_| self.drag != Some(Drag::Moved))?;
        let top = bar_top(row, self.list_height())?;
        Some(Place {
            row,
            corner: Point::new(self.size.width - EDGE, top + self.list_top()),
            revision: self.painted.1,
        })
    }

    /// Show, move or hide the bar as this frame finds the row it follows. A
    /// frame that finds the same row at the same place does nothing more.
    pub(super) fn follow_bar(&mut self, now: Instant<PageLoad>) {
        if matches!(self.bar.follows, Follows::Pointer(_))
            && (self.reads.pointing)(self.region) == Pointing::Left
        {
            self.bar_leaves();
        }
        let place = self.bar_place();
        match (self.bar.standing, place) {
            (Standing::Shown(shown, _), Some(place)) if shown == place => {}
            (Standing::Shown(_, message), _) => {
                // The message of the bar moved, or changed: its bar follows.
                let moved = place
                    .and_then(|place| self.bar_at(place))
                    .filter(|bar| Some(bar.target.message) == message);
                let (Some(place), Some(bar)) = (place, moved) else {
                    self.bar_waits();
                    return;
                };
                self.bar.standing = Standing::Shown(place, message);
                (self.reads.show_row_bar)(self.region, Some(bar));
            }
            (Standing::Waits(_), None) => self.bar.standing = Standing::Waits(None),
            (Standing::Waits(since), Some(place)) => {
                let since = since.unwrap_or(now);
                if now - since < REST {
                    self.bar.standing = Standing::Waits(Some(since));
                    return;
                }
                let bar = self.bar_at(place);
                let message = bar.as_ref().map(|bar| bar.target.message);
                self.bar.standing = Standing::Shown(place, message);
                if bar.is_some() {
                    (self.reads.show_row_bar)(self.region, bar);
                }
            }
        }
    }

    /// The bar of the message at `place`, `None` for a row that offers no
    /// main action.
    fn bar_at(&self, place: Place) -> Option<RowBar> {
        let target = self.target_of_row(place.row.index)?;
        let me = (self.reads.me)();
        bar_actions(&target, me).next()?;
        Some(RowBar {
            region: self.region,
            target,
            corner: place.corner,
        })
    }
}
