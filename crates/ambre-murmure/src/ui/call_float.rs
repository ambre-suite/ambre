//! The call away from its channel: the bubble over the phone width, and the pill under it (the
//! Murmure calls spec, section 3).
//!
//! The call lives in the page, so it goes on while Murmure shows another channel, a thread or the
//! channel list (`MURMURE-701`). The page then shows the call where the member is. A bubble rests
//! in a corner of the content (`MURMURE-696`, `MURMURE-703`), and a pill sits under the header on a
//! phone (`MURMURE-697`). This module decides when it shows, where the bubble rests and what its clock
//! reads. The page draws it in its DOM.
//!
//! A press on the faces of the bubble opens its mini video (`MURMURE-699`). The render runtime of
//! the page draws that video, never an element over the canvas (`CALL-015`). So the bubble
//! publishes the box of its mini video, and the runtime places the picture by that box, in each
//! application alike.
//!
//! A member who follows a presenter reads the follow banner over the content: the face and the
//! name of the presenter, and `Stop following` (`MURMURE-797`).

use ambre_client_core::PanelSide;
use ambre_core::id::{Channel, Id, User};
use ambre_core::index::Pos;
use ambre_core::{Css, FracMs, Point, Px, Size, TimeSpan, VideoSlots, View};
use ambre_draw::Rect;

use crate::ui::call_controls::CallPhase;

/// Whether the page shows the call away from its channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Float {
    /// No call, or the channel region of the call is in view.
    Hidden,
    /// The call goes on away from its channel: the bubble, or the pill on a phone.
    Shown,
}

impl Float {
    /// Whether the call floats, from the phase of the call, the channel it lives in and the
    /// channel the view shows (`MURMURE-696`, `MURMURE-697`).
    #[must_use]
    pub fn of(phase: CallPhase, call: Option<Id<Channel>>, shown: Option<Id<Channel>>) -> Self {
        match (phase, call) {
            (CallPhase::InCall(_), Some(call)) if shown != Some(call) => Self::Shown,
            _ => Self::Hidden,
        }
    }
}

/// The corner of the content the bubble rests in (`MURMURE-703`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corner {
    /// The top left corner.
    TopLeft,
    /// The top right corner.
    TopRight,
    /// The bottom left corner.
    BottomLeft,
    /// The bottom right corner, where the bubble first rests.
    #[default]
    BottomRight,
}

impl Corner {
    /// The corner nearest the centre `at` of a bubble released over a content of `area`.
    #[must_use]
    pub fn nearest(at: (Px<View>, Px<View>), area: Size<Px<View>>) -> Self {
        let left = at.0 < area.width / 2.0;
        let top = at.1 < area.height / 2.0;
        match (top, left) {
            (true, true) => Self::TopLeft,
            (true, false) => Self::TopRight,
            (false, true) => Self::BottomLeft,
            (false, false) => Self::BottomRight,
        }
    }

    /// The corner the bubble rests in until a drag rests it elsewhere (`MURMURE-703`). A member
    /// who follows a presenter reads the document beside its context panel. The bubble then
    /// takes the bottom corner on the other side (`MURMURE-851`).
    #[must_use]
    pub const fn first(following: Following, panel: PanelSide) -> Self {
        match (following, panel) {
            (Following::Free, _) | (Following::Presenter(_), PanelSide::Left) => Self::BottomRight,
            (Following::Presenter(_), PanelSide::Right) => Self::BottomLeft,
        }
    }

    /// The word of the corner in the markup, which the stylesheet places.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomRight => "bottom-right",
        }
    }
}

/// Whether the bubble shows its mini video, which a press on its faces sets (`MURMURE-699`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mini {
    /// The bubble shows the faces alone.
    #[default]
    Folded,
    /// The bubble shows the mini video under its faces.
    Open,
}

impl Mini {
    /// The state after a press on the faces.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Folded => Self::Open,
            Self::Open => Self::Folded,
        }
    }
}

/// The box of the mini video of the bubble, as the bubble last measured it, in CSS pixels of the
/// window. The render runtime draws the picture through it (`MURMURE-699`). A box of no size
/// holds no picture, so none exists.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MiniBox {
    /// The box on the page, of a size above zero.
    page: Rect,
}

impl MiniBox {
    /// The box at `page`, or `None` for a box of no size: a box the stylesheet hides.
    #[must_use]
    pub fn on_page(page: Rect) -> Option<Self> {
        (page.width() > 0.0 && page.height() > 0.0).then_some(Self { page })
    }

    /// The box on a canvas whose top left corner sits at `origin` on the page. A canvas pixel is
    /// a CSS pixel (`CANVAS-032`), so the offset is the whole conversion.
    #[must_use]
    pub fn on_canvas(self, origin: Point<Px<Css>>) -> Rect {
        let (dx, dy) = (f64::from(origin.x.get()), f64::from(origin.y.get()));
        self.page - ambre_draw::Vec2::new(dx, dy)
    }
}

/// The received videos the mini video of the bubble chooses from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Received {
    /// The slot of the received screen, while one arrives.
    pub screen: Option<Pos<VideoSlots>>,
    /// The slot that carries the camera of the member who spoke last, while one does.
    pub speaker: Option<Pos<VideoSlots>>,
}

impl Received {
    /// The slot the mini video draws: the screen first, then the camera of the member who spoke
    /// last. A speaker whose camera no slot carries leaves the faces alone, and the page asks the
    /// SFU for nothing more (`MURMURE-699`, `MURMURE-702`).
    #[must_use]
    pub fn mini(self) -> Option<Pos<VideoSlots>> {
        self.screen.or(self.speaker)
    }
}

/// Whether the member follows the view of a presenter, which the follow banner shows
/// (`MURMURE-797`). Present sets it (`MURMURE-705`), and `Stop following` clears it
/// (`MURMURE-798`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Following {
    /// The member follows nobody: no banner shows.
    #[default]
    Free,
    /// The member follows the view of this presenter.
    Presenter(Id<User>),
}

impl Following {
    /// The presenter the member follows, if any.
    #[must_use]
    pub const fn presenter(self) -> Option<Id<User>> {
        match self {
            Self::Free => None,
            Self::Presenter(user) => Some(user),
        }
    }
}

/// The clock of the bubble and of the pill: the minutes and the seconds of `elapsed`, as
/// `mm:ss`, then `h:mm:ss` past an hour.
#[must_use]
pub fn clock(elapsed: TimeSpan<FracMs>) -> String {
    let seconds = (elapsed.get().max(0.0) / 1000.0).floor();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a call lasts far less than the seconds a u64 holds, and the floor is not negative"
    )]
    let seconds = seconds as u64;
    let (h, m, s) = (seconds / 3600, (seconds / 60) % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "call_float_tests.rs"]
mod tests;
