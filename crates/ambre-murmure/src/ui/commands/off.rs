//! Why a command of Murmure cannot run now (`ambre-spec-shell.md` section 2, a
//! command that is off).
//!
//! The palette and the menus ask here, with what the page last held. A chord
//! asks nothing first.

use super::{
    ACCEPT, BACK_TO_CALL, CAMERA_OFF, CAMERA_ON, COPY_LINK, COPY_TEXT, DECLINE, DELETE, DEVICES,
    EDIT, FILL, HANG_UP, JOIN_CALL, MARK_UNREAD, MUTE, NEXT_PAGE, PARTICIPANTS, PIN, PIN_MESSAGE,
    PREVIOUS_PAGE, REACT, REPLY, SHARE_SCREEN, SHOW_SPACE, SHRINK, START_CALL, STOP_SHARING,
    UNMUTE, UNPIN, UNPIN_MESSAGE,
};
use crate::SpaceRanks;
use crate::ui::call_controls::{CallPhase, Camera, CameraPress, Microphone, Share, SharePress};
use crate::ui::call_devices::AudioOnly;
use crate::ui::call_videos::{Fill, Paging, Turn};
use ambre_commands::{TitleWords, words};
use ambre_core::index::Len;
use ambre_core::{Commands, StaticKey};

const NO_MESSAGE: TitleWords = words!("Open the menu of a message first");
const NO_CHANNEL: TitleWords = words!("Open a channel first");
const NOBODY: TitleWords = words!("Nobody else is here to answer");
const NO_CALL: TitleWords = words!("You are in no call");
const IN_CALL: TitleWords = words!("You are in a call");
const ASKED: TitleWords = words!("The browser waits for your answer");
const IS_MUTED: TitleWords = words!("The microphone is muted");
const IS_LIVE: TitleWords = words!("The microphone is on");
const CAMERA_RUNS: TitleWords = words!("The camera is on");
const CAMERA_RESTS: TitleWords = words!("The camera is off");
const HELD_OFF: TitleWords = words!("The audio only switch holds the camera off");
const SHARES: TitleWords = words!("You share a screen");
const SHARES_NONE: TitleWords = words!("You share no screen");
const IS_FILLED: TitleWords = words!("The call fills the channel");
const IS_BAND: TitleWords = words!("The call shows as a band");
const NO_PAGE: TitleWords = words!("The call has no other page that way");
const NO_RING: TitleWords = words!("No call rings");
const NO_SPACE: TitleWords = words!("You have no space of that number");
const ON_A_PICTURE: TitleWords = words!("Pin a participant from their picture");

/// Where a call can start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Callee {
    /// The page shows no channel.
    NoChannel,
    /// Everybody else left the channel shown.
    Nobody,
    /// The channel shown.
    Channel,
}

/// Whether a menu names a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aimed {
    /// None does, as in the palette.
    Nowhere,
    /// The menu of a message is open.
    AtMessage,
}

/// Whether a call of another member rings on this page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rings {
    /// None does.
    Quiet,
    /// One waits for an answer.
    Here,
}

/// What the page holds, as far as its commands depend on it.
#[derive(Debug, Clone, Copy)]
pub struct Standing {
    pub aimed: Aimed,
    pub callee: Callee,
    /// The spaces of the switcher.
    pub spaces: Len<SpaceRanks>,
    pub call: CallPhase,
    pub camera: Camera,
    pub audio_only: AudioOnly,
    pub share: Share,
    pub fill: Fill,
    pub paging: Paging,
    pub rings: Rings,
}

impl Standing {
    /// Why `id` cannot run now, and `None` for a command that runs.
    #[must_use]
    pub fn why_off(&self, id: StaticKey<Commands>) -> Option<TitleWords> {
        match id {
            JOIN_CALL | REPLY | REACT | MARK_UNREAD | COPY_TEXT | COPY_LINK | PIN_MESSAGE
            | UNPIN_MESSAGE | EDIT | DELETE => (self.aimed == Aimed::Nowhere).then_some(NO_MESSAGE),
            START_CALL => match (self.callee, self.call) {
                (_, CallPhase::InCall(_)) => Some(IN_CALL),
                (_, CallPhase::Asking) => Some(ASKED),
                (Callee::NoChannel, _) => Some(NO_CHANNEL),
                (Callee::Nobody, _) => Some(NOBODY),
                (Callee::Channel, CallPhase::Idle | CallPhase::Refused(_)) => None,
            },
            ACCEPT | DECLINE => (self.rings == Rings::Quiet).then_some(NO_RING),
            MUTE | UNMUTE | CAMERA_ON | CAMERA_OFF | SHARE_SCREEN | STOP_SHARING | FILL
            | SHRINK | PARTICIPANTS | DEVICES | PREVIOUS_PAGE | NEXT_PAGE | BACK_TO_CALL
            | HANG_UP | PIN | UNPIN => match self.call {
                CallPhase::InCall(microphone) => self.why_off_in_call(id, microphone),
                CallPhase::Idle | CallPhase::Asking | CallPhase::Refused(_) => Some(NO_CALL),
            },
            id => {
                let rank = SHOW_SPACE.iter().position(|space| *space == id)?;
                (rank >= self.spaces.to_usize()).then_some(NO_SPACE)
            }
        }
    }

    /// [`Self::why_off`] for a verb of the call the page is in.
    fn why_off_in_call(
        &self,
        id: StaticKey<Commands>,
        microphone: Microphone,
    ) -> Option<TitleWords> {
        let stays = |way| self.paging.turned(way) == self.paging.page;
        match (id, self.camera.press(), self.share.press()) {
            (MUTE, ..) => (microphone == Microphone::Muted).then_some(IS_MUTED),
            (UNMUTE, ..) => (microphone == Microphone::Live).then_some(IS_LIVE),
            (CAMERA_ON | CAMERA_OFF, CameraPress::Wait, _)
            | (SHARE_SCREEN | STOP_SHARING, _, SharePress::Wait) => Some(ASKED),
            (CAMERA_ON, CameraPress::Open, _) => self.audio_only.is_on().then_some(HELD_OFF),
            (CAMERA_ON, CameraPress::Stop, _) => Some(CAMERA_RUNS),
            (CAMERA_OFF, CameraPress::Open, _) => Some(CAMERA_RESTS),
            (SHARE_SCREEN, _, SharePress::Stop) => Some(SHARES),
            (STOP_SHARING, _, SharePress::Open) => Some(SHARES_NONE),
            (FILL, ..) => (self.fill == Fill::Region).then_some(IS_FILLED),
            (SHRINK, ..) => (self.fill == Fill::Band).then_some(IS_BAND),
            (PREVIOUS_PAGE, ..) => stays(Turn::Previous).then_some(NO_PAGE),
            (NEXT_PAGE, ..) => stays(Turn::Next).then_some(NO_PAGE),
            // A pin acts on one participant, and the palette names none.
            (PIN | UNPIN, ..) => Some(ON_A_PICTURE),
            _ => None,
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "off_tests.rs"]
mod tests;
