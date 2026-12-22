//! The pure model of the show (`toile-presentation`, section 4): what a key
//! does while the board presents, and what a touch on the screen means. The
//! view feeds it each key, and turns each [`ShowAction`] into a command. The
//! chrome reads the grid, the blank screen and the laser off it. No DOM and
//! no document: it is host-tested, like `ui::find`.

use ambre_commands::{Key, KeyChar, ModifierKeys};
use ambre_core::index::{Len, Pos};
use ambre_core::{Flags, Px, View};
use kurbo::Point;

use crate::logic::command::{Slide, SlidePosition};

/// The distance a finger travels sideways before the show reads a swipe, in
/// CSS pixels. Under it the touch is a tap or nothing (`TOILE-UI-483`).
const SWIPE_MIN: Px<View> = Px::<View>::new(40.0);

/// The distance under which a touch is a tap, in CSS pixels.
const TAP_SLOP: Px<View> = Px::<View>::new(8.0);

/// The motion the user asks of the page. Under reduced motion a slide change
/// cuts to the next slide, with no glide and no fade (`TOILE-UI-474`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    #[default]
    Full,
    Reduced,
}

impl Motion {
    /// The length a transition of `dur` takes under this motion.
    #[must_use]
    pub fn transition(self, dur: std::time::Duration) -> std::time::Duration {
        match self {
            Self::Full => dur,
            Self::Reduced => std::time::Duration::ZERO,
        }
    }
}

/// Where the show stands on screen: the touch in flight and the frames the
/// stage clips to. Local to this viewer, never sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShowGeometry {
    /// Where a finger went down, read back when it lifts to tell a swipe
    /// from a tap (`TOILE-UI-483`).
    pub touch: Option<Point>,
    /// The world box of the slide on screen, which the stage clips the show
    /// to (`TOILE-UI-470`).
    pub frame: Option<kurbo::Rect>,
    /// The world box of the slide before it, which a glide starts from.
    pub from: Option<kurbo::Rect>,
    /// The world box of every slide, in show order, which the slide grid
    /// lays out (`TOILE-UI-478`).
    pub deck: Vec<Option<kurbo::Rect>>,
}

/// What the control bar draws pressed (`TOILE-UI-473`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShowBar {
    /// Whether the slide grid is open.
    pub grid: super::PanelState,
    /// Whether the laser is on.
    pub laser: Laser,
}

/// A press on the control bar that the view answers, not the Logic thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowIntent {
    /// The grid button: `G`.
    Grid,
    /// The laser button: `L`.
    Laser,
}

/// The colour a blanked screen takes (`TOILE-UI-479`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blank {
    Black,
    White,
}

/// Whether the laser follows the pointer (`TOILE-UI-482`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Laser {
    #[default]
    Off,
    On,
}

/// What one key asks of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowAction {
    /// One slide on.
    Next,
    /// One slide back.
    Prev,
    /// That slide, already clamped to the deck.
    Goto(Pos<Slide>),
    /// End the show.
    Leave,
    /// Open the presenter view.
    PresenterView,
    /// A state the chrome draws changed: the grid, the blank, the number or the laser.
    Changed,
    /// Not a key of the show: the keymap keeps it.
    Ignored,
}

/// What a touch that lifted means (`TOILE-UI-483`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swipe {
    Next,
    Prev,
    Tap,
    Nothing,
}

/// The show's own state: a number being typed, the grid and its cursor, the
/// blank screen and the laser. Local to this viewer, never sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShowState {
    /// The one-based slide number typed so far, as a count through it.
    typed: Option<Len<Slide>>,
    /// The slide under the grid's cursor while the grid is open.
    grid: Option<Pos<Slide>>,
    blank: Option<Blank>,
    laser: Laser,
    /// The slides in one row of the grid, which `Up` and `Down` step by. The
    /// view sets it from the screen; zero reads as one.
    grid_row: Len<Slide>,
}

impl ShowState {
    /// Set how many slides one row of the grid holds (`TOILE-UI-478`).
    pub fn set_grid_row(&mut self, row: Len<Slide>) {
        self.grid_row = row;
    }

    /// The slide number typed so far, `None` when no digit is pending.
    pub fn typed(&self) -> Option<Len<Slide>> {
        self.typed
    }

    /// The grid's cursor, `None` while the grid is closed.
    pub fn grid(&self) -> Option<Pos<Slide>> {
        self.grid
    }

    /// The blank screen, `None` while the slide shows.
    pub fn blank(&self) -> Option<Blank> {
        self.blank
    }

    /// Whether the laser is on.
    pub fn laser(&self) -> Laser {
        self.laser
    }

    /// What the control bar draws pressed.
    pub fn bar(&self) -> ShowBar {
        ShowBar {
            grid: if self.grid.is_some() {
                super::PanelState::Open
            } else {
                super::PanelState::Closed
            },
            laser: self.laser,
        }
    }

    /// Forget every open state, for a show that ends or starts.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Turn the laser on or off, from the control bar.
    pub fn toggle_laser(&mut self) {
        self.laser = match self.laser {
            Laser::Off => Laser::On,
            Laser::On => Laser::Off,
        };
    }

    /// Open the grid on `at`, or close it, from the control bar.
    pub fn toggle_grid(&mut self, at: Pos<Slide>) {
        self.grid = match self.grid {
            Some(_) => None,
            None => Some(at),
        };
    }

    /// A slide picked in the grid: it closes, and the show moves there
    /// (`TOILE-UI-478`).
    pub fn pick(&mut self, slide: Pos<Slide>, count: Len<Slide>) -> ShowAction {
        self.grid = None;
        ShowAction::Goto(slide.within(count))
    }

    /// What `key` does on the show at `now` (`TOILE-UI-475` to `TOILE-UI-482`).
    /// A chord with the primary key or Alt is never the show's, so the keymap
    /// keeps `F5`, the palette and the browser's own chords.
    pub fn key(&mut self, key: Key, mods: Flags<ModifierKeys>, now: SlidePosition) -> ShowAction {
        if mods.contains(ModifierKeys::PRIMARY) || mods.contains(ModifierKeys::ALT) {
            return ShowAction::Ignored;
        }
        // A blank screen comes back on any key, and that key does nothing
        // else, so a presenter never skips a slide to lift it.
        if self.blank.take().is_some() {
            return ShowAction::Changed;
        }
        let count = now.count();
        if let Some(cursor) = self.grid {
            return self.grid_key(key, cursor, count);
        }
        if let Key::Char(c) = key
            && let Some(d) = c.get().to_digit(10)
        {
            let so_far = self.typed.map_or(0, Len::get);
            let next = so_far
                .saturating_mul(10)
                .saturating_add(d)
                .min(MAX_TYPED.get());
            self.typed = Some(Len::<Slide>::new(next));
            return ShowAction::Changed;
        }
        if let Some(typed) = self.typed.take() {
            return match (key, typed.last()) {
                (Key::Enter, Some(slide)) => ShowAction::Goto(slide.within(count)),
                (Key::Enter | Key::Escape, None) | (Key::Escape, Some(_)) => ShowAction::Changed,
                _ => self.plain_key(key, now),
            };
        }
        self.plain_key(key, now)
    }

    /// A key with no grid, no blank and no number pending.
    fn plain_key(&mut self, key: Key, now: SlidePosition) -> ShowAction {
        let count = now.count();
        match key {
            Key::ArrowRight | Key::ArrowDown | Key::Space | Key::PageDown | Key::Enter => {
                ShowAction::Next
            }
            Key::ArrowLeft | Key::ArrowUp | Key::PageUp | Key::Backspace => ShowAction::Prev,
            Key::Home => ShowAction::Goto(Pos::<Slide>::ZERO),
            Key::End => count.last().map_or(ShowAction::Ignored, ShowAction::Goto),
            Key::Escape => ShowAction::Leave,
            Key::Char(c) => match c {
                KeyChar::N => ShowAction::Next,
                KeyChar::P => ShowAction::Prev,
                KeyChar::S => ShowAction::PresenterView,
                KeyChar::G => {
                    self.grid = Some(now.index());
                    ShowAction::Changed
                }
                KeyChar::B => self.blanked(Blank::Black),
                KeyChar::W => self.blanked(Blank::White),
                KeyChar::L => {
                    self.toggle_laser();
                    ShowAction::Changed
                }
                _ => ShowAction::Ignored,
            },
            _ => ShowAction::Ignored,
        }
    }

    /// Blank the screen in `colour`.
    fn blanked(&mut self, colour: Blank) -> ShowAction {
        self.blank = Some(colour);
        ShowAction::Changed
    }

    /// A key while the grid is open: the arrows and the two ends move its
    /// cursor, `Enter` and `Space` pick, `G` and `Escape` close it.
    fn grid_key(&mut self, key: Key, cursor: Pos<Slide>, count: Len<Slide>) -> ShowAction {
        let row = if self.grid_row.is_zero() {
            Len::<Slide>::ONE
        } else {
            self.grid_row
        };
        let moved = match key {
            Key::ArrowRight => cursor.next().within(count),
            Key::ArrowLeft => cursor.prev().unwrap_or(Pos::<Slide>::ZERO),
            Key::ArrowUp => cursor.checked_sub(row).unwrap_or(cursor),
            Key::ArrowDown => row_below(cursor, row, count),
            Key::Home => Pos::<Slide>::ZERO,
            Key::End => count.last().unwrap_or(Pos::<Slide>::ZERO),
            Key::Enter | Key::Space => return self.pick(cursor, count),
            Key::Escape | Key::Char(KeyChar::G) => {
                self.grid = None;
                return ShowAction::Changed;
            }
            _ => return ShowAction::Ignored,
        };
        self.grid = Some(moved);
        ShowAction::Changed
    }
}

/// The slide one row below `cursor` in a grid of `row` slides per row. A
/// short last row takes its last slide, and the last row stays put.
fn row_below(cursor: Pos<Slide>, row: Len<Slide>, count: Len<Slide>) -> Pos<Slide> {
    let below = Pos::<Slide>::new(cursor.get().saturating_add(row.get()));
    if below.get() < count.get() {
        return below;
    }
    let last = count.last().unwrap_or(Pos::<Slide>::ZERO);
    if last.get() / row.get() > cursor.get() / row.get() {
        last
    } else {
        cursor
    }
}

/// The largest slide number the show keeps typing toward: past it a digit
/// changes nothing, so a held key never overflows.
const MAX_TYPED: Len<Slide> = Len::<Slide>::new(99_999);

/// What a touch from `down` to `up` means on the show (`TOILE-UI-483`). A
/// mostly horizontal travel past [`SWIPE_MIN`] steps: to the left moves on.
/// A travel under [`TAP_SLOP`] is a tap. A point that is not a number
/// means nothing.
pub fn swipe(down: Point, up: Point) -> Swipe {
    let travel = up - down;
    if !travel.x.is_finite() || !travel.y.is_finite() {
        return Swipe::Nothing;
    }
    let slop = f64::from(TAP_SLOP.get());
    let swipe_min = f64::from(SWIPE_MIN.get());
    if travel.hypot() < slop {
        return Swipe::Tap;
    }
    if travel.x.abs() < swipe_min || travel.x.abs() < 2.0 * travel.y.abs() {
        return Swipe::Nothing;
    }
    if travel.x < 0.0 {
        Swipe::Next
    } else {
        Swipe::Prev
    }
}

#[cfg(test)]
#[path = "show_tests.rs"]
mod tests;
