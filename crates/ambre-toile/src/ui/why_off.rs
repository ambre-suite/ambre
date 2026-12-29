//! Why a command of the board cannot run on the selection as it stands
//! (`ambre-spec-shell.md` section 2, a command that is off).
//!
//! The panel, the menus, the palette and the bar over a selection ask here,
//! with the [`CtxScope`] the view last published. A chord asks nothing first,
//! so the view and the Logic thread answer it.

use ambre_commands::{TitleWords, words};
use ambre_core::{Commands, Count, StaticKey};

use super::combine::{self, Combinable};
use super::menu::{self, Charted, ClickSite, CtxScope, FrameHeld, GroupHeld, NoteLines, Openable};
use super::{arrow, menu_bar};
use crate::message::Elements;
use crate::ui::marks::Votable;

const NOTHING: TitleWords = words!("Select an object first");
const NO_TWO: TitleWords = words!("Select two objects or more first");
const NO_THREE: TitleWords = words!("Select three objects or more first");
const NO_LONE: TitleWords = words!("Select one object first");
const NO_GROUP: TitleWords = words!("Select a group first");
const NO_NOTE: TitleWords = words!("Select one note first");
const NO_LINES: TitleWords = words!("Select one unlocked note of two lines or more first");
const NO_SHAPES: TitleWords = words!("Select two closed and unlocked shapes or more first");
const NO_ARROW: TitleWords = words!("Select an arrow first");
const NO_FRAME: TitleWords = words!("Select a frame first");
const NO_FRAME_AROUND: TitleWords = words!("No frame contains the selection");
const IN_NO_FRAME: TitleWords = words!("The selection is in no frame");
const NO_CHART: TitleWords = words!("Select a chart first");
const NO_LINK: TitleWords = words!("The selection holds no link");
const NO_TEXT: TitleWords = words!("Select one object that holds a text first");
const LOCKED: TitleWords = words!("The selection is locked");
const NOT_LOCKED: TitleWords = words!("The selection is not locked");

impl CtxScope {
    /// Why `id` cannot run on this selection, and `None` for a command that
    /// runs or that reads no selection.
    #[must_use]
    pub fn why_off(&self, id: StaticKey<Commands>) -> Option<TitleWords> {
        let none = self.count == Count::ZERO;
        let lone = self.count == Count::<Elements>::new(1);
        // One unlocked element is enough: a command passes over the locked
        // ones (`TOILE-033`).
        let locked = self.locks.any_locked() && !self.locks.any_unlocked();
        let free = |needs: Option<TitleWords>| needs.or(locked.then_some(LOCKED));
        match id {
            menu::COPY => none.then_some(NOTHING),
            menu::CUT | menu::DUPLICATE => free(none.then_some(NOTHING)),
            // An arrow alone has an order and a deletion.
            menu::DELETE | menu::BRING_FRONT | menu::FORWARD | menu::BACKWARD | menu::SEND_BACK => {
                free((self.site == ClickSite::Canvas).then_some(NOTHING))
            }
            menu::GROUP => free((!self.multi()).then_some(NO_TWO)),
            menu::UNGROUP => free((self.groups == GroupHeld::NoGroup).then_some(NO_GROUP)),
            menu::LOCK => free(none.then_some(NOTHING)),
            menu::UNLOCK => none
                .then_some(NOTHING)
                .or((!self.locks.any_locked()).then_some(NOT_LOCKED)),
            menu::ALIGN_LEFT
            | menu::ALIGN_HCENTER
            | menu::ALIGN_RIGHT
            | menu::ALIGN_TOP
            | menu::ALIGN_VCENTER
            | menu::ALIGN_BOTTOM => free((!self.multi()).then_some(NO_TWO)),
            menu::DISTRIBUTE_H | menu::DISTRIBUTE_V => {
                free((self.count < Count::<Elements>::new(3)).then_some(NO_THREE))
            }
            menu::ADD_TO_FRAME => match (none, &self.containing_frame) {
                (true, _) => Some(NOTHING),
                (_, None) => Some(NO_FRAME_AROUND),
                _ => None,
            },
            menu::REMOVE_FROM_FRAME => none
                .then_some(NOTHING)
                .or((self.framed == FrameHeld::Unframed).then_some(IN_NO_FRAME)),
            menu::EXPORT_FRAME_PNG => self.frame.is_none().then_some(NO_FRAME),
            menu::EDIT_TEXT => (self.text == Openable::No).then_some(NO_TEXT),
            menu::SPLIT_LINES => (self.lines == NoteLines::Whole).then_some(NO_LINES),
            menu::VOTE => (self.marks.votable == Votable::No).then_some(NO_NOTE),
            menu::REACT_THUMBSUP
            | menu::REACT_HEART
            | menu::REACT_CHECK
            | menu::REACT_PARTY
            | menu_bar::ZOOM_TO_SELECTION => none.then_some(NOTHING),
            menu_bar::LINK_SET => free((!lone).then_some(NO_LONE)),
            menu_bar::LINK_CLEAR => free(self.marks.link.is_none().then_some(NO_LINK)),
            id if menu_bar::CHART_PICTURES.contains(&id) => {
                (self.chart == Charted::No).then_some(NO_CHART)
            }
            id if combine::ALL.contains(&id) => {
                (self.combines == Combinable::No).then_some(NO_SHAPES)
            }
            id if arrow::LINES.contains(&id) || arrow::HEADS.contains(&id) => {
                (self.arrows == Count::ZERO).then_some(NO_ARROW)
            }
            _ => None,
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "why_off_tests.rs"]
mod tests;
