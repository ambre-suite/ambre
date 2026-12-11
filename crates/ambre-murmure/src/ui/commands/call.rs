//! The commands of a call: their ids, their titles, their chords, and the
//! verb each names (the Murmure calls spec).
use ambre_commands::{CallVerb, Command, Home};
use ambre_core::id::{Channel, Id, User};
use ambre_core::{Categories, Commands, StaticKey};

/// The verbs on the call of the page. The icons of the call reach them, and the palette too
/// (`MURMURE-730`, `MURMURE-731`).
const CALL: StaticKey<Categories> = StaticKey::<Categories>::new("call");

/// The command of the call icon titled "Start a call" (`MURMURE-730`).
pub const START_CALL: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.start");

/// The command of the call icon titled "Mute" (`MURMURE-730`).
pub const MUTE: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.mute");

/// The command of the call icon titled "Unmute" (`MURMURE-730`).
pub const UNMUTE: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.unmute");

/// The command of the call icon titled "Turn the camera on" (`MURMURE-730`).
pub const CAMERA_ON: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.camera_on");

/// The command of the call icon titled "Turn the camera off" (`MURMURE-730`).
pub const CAMERA_OFF: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.camera_off");

/// The command of the call icon titled "Share the screen" (`MURMURE-730`).
pub const SHARE_SCREEN: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.call.share_screen");

/// The command of the call icon titled "Stop sharing the screen" (`MURMURE-730`).
pub const STOP_SHARING: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.call.stop_sharing");

/// The command of the call icon titled "Fill the channel region with the call" (`MURMURE-730`).
pub const FILL: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.fill");

/// The command of the call icon titled "Shrink the call to a band" (`MURMURE-730`).
pub const SHRINK: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.shrink");

/// The command of the call icon titled "Participants" (`MURMURE-730`).
pub const PARTICIPANTS: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.call.participants");

/// The command of the call icon titled "Call devices" (`MURMURE-730`).
pub const DEVICES: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.devices");

/// The command of the call icon titled "Previous page of the call" (`MURMURE-730`).
pub const PREVIOUS_PAGE: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.call.previous_page");

/// The command of the call icon titled "Next page of the call" (`MURMURE-730`).
pub const NEXT_PAGE: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.next_page");

/// The command of the call icon titled "Back to the channel of the call" (`MURMURE-730`).
pub const BACK_TO_CALL: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.back");

/// The command of the call icon titled "Hang up" (`MURMURE-730`).
pub const HANG_UP: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.hang_up");

/// The command of the call icon titled "Accept the call" (`MURMURE-730`).
pub const ACCEPT: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.accept");

/// The command of the call icon titled "Decline the call" (`MURMURE-730`).
pub const DECLINE: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.decline");

/// The command of the call icon titled "Pin" (`MURMURE-730`).
pub const PIN: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.pin");

/// The command of the call icon titled "Unpin" (`MURMURE-730`).
pub const UNPIN: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.call.unpin");

const CALL_START_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Start a call",
    fr: "Lancer un appel",
};

const CALL_MUTE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Mute",
    fr: "Couper le micro",
};

const CALL_UNMUTE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Unmute",
    fr: "R\u{e9}activer le micro",
};

const CALL_CAMERA_ON_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Turn the camera on",
    fr: "Activer la cam\u{e9}ra",
};

const CALL_CAMERA_OFF_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Turn the camera off",
    fr: "Couper la cam\u{e9}ra",
};

const CALL_SHARE_SCREEN_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Share the screen",
    fr: "Partager l'\u{e9}cran",
};

const CALL_STOP_SHARING_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Stop sharing the screen",
    fr: "Arr\u{ea}ter le partage d'\u{e9}cran",
};

const CALL_FILL_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Fill the channel region with the call",
    fr: "\u{c9}tendre l'appel \u{e0} toute la zone du canal",
};

const CALL_SHRINK_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Shrink the call to a band",
    fr: "R\u{e9}duire l'appel \u{e0} un bandeau",
};

const CALL_PARTICIPANTS_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Participants",
    fr: "Participants",
};

const CALL_DEVICES_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Call devices",
    fr: "P\u{e9}riph\u{e9}riques de l'appel",
};

const CALL_PREVIOUS_PAGE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Previous page of the call",
    fr: "Page pr\u{e9}c\u{e9}dente de l'appel",
};

const CALL_NEXT_PAGE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Next page of the call",
    fr: "Page suivante de l'appel",
};

const CALL_BACK_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Back to the channel of the call",
    fr: "Revenir au canal de l'appel",
};

const CALL_HANG_UP_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Hang up",
    fr: "Raccrocher",
};

const CALL_ACCEPT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Accept the call",
    fr: "Accepter l'appel",
};

const CALL_DECLINE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Decline the call",
    fr: "Refuser l'appel",
};

const CALL_PIN_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Pin",
    fr: "\u{c9}pingler",
};

const CALL_UNPIN_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Unpin",
    fr: "D\u{e9}s\u{e9}pingler",
};

/// The description of [`START_CALL`], which its icon reads for its tooltip.
pub const START_CALL_COMMAND: Command = Command {
    id: START_CALL,
    title: CALL_START_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`MUTE`], which its icon reads for its tooltip.
pub const MUTE_COMMAND: Command = Command {
    id: MUTE,
    title: CALL_MUTE_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`UNMUTE`], which its icon reads for its tooltip.
pub const UNMUTE_COMMAND: Command = Command {
    id: UNMUTE,
    title: CALL_UNMUTE_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`CAMERA_ON`], which its icon reads for its tooltip.
pub const CAMERA_ON_COMMAND: Command = Command {
    id: CAMERA_ON,
    title: CALL_CAMERA_ON_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`CAMERA_OFF`], which its icon reads for its tooltip.
pub const CAMERA_OFF_COMMAND: Command = Command {
    id: CAMERA_OFF,
    title: CALL_CAMERA_OFF_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`SHARE_SCREEN`], which its icon reads for its tooltip.
pub const SHARE_SCREEN_COMMAND: Command = Command {
    id: SHARE_SCREEN,
    title: CALL_SHARE_SCREEN_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`STOP_SHARING`], which its icon reads for its tooltip.
pub const STOP_SHARING_COMMAND: Command = Command {
    id: STOP_SHARING,
    title: CALL_STOP_SHARING_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`FILL`], which its icon reads for its tooltip.
pub const FILL_COMMAND: Command = Command {
    id: FILL,
    title: CALL_FILL_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`SHRINK`], which its icon reads for its tooltip.
pub const SHRINK_COMMAND: Command = Command {
    id: SHRINK,
    title: CALL_SHRINK_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`PARTICIPANTS`], which its icon reads for its tooltip.
pub const PARTICIPANTS_COMMAND: Command = Command {
    id: PARTICIPANTS,
    title: CALL_PARTICIPANTS_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`DEVICES`], which its icon reads for its tooltip.
pub const DEVICES_COMMAND: Command = Command {
    id: DEVICES,
    title: CALL_DEVICES_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`PREVIOUS_PAGE`], which its icon reads for its tooltip.
pub const PREVIOUS_PAGE_COMMAND: Command = Command {
    id: PREVIOUS_PAGE,
    title: CALL_PREVIOUS_PAGE_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`NEXT_PAGE`], which its icon reads for its tooltip.
pub const NEXT_PAGE_COMMAND: Command = Command {
    id: NEXT_PAGE,
    title: CALL_NEXT_PAGE_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`BACK_TO_CALL`], which its icon reads for its tooltip.
pub const BACK_TO_CALL_COMMAND: Command = Command {
    id: BACK_TO_CALL,
    title: CALL_BACK_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`HANG_UP`], which its icon reads for its tooltip.
pub const HANG_UP_COMMAND: Command = Command {
    id: HANG_UP,
    title: CALL_HANG_UP_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`ACCEPT`], which its icon reads for its tooltip.
pub const ACCEPT_COMMAND: Command = Command {
    id: ACCEPT,
    title: CALL_ACCEPT_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`DECLINE`], which its icon reads for its tooltip.
pub const DECLINE_COMMAND: Command = Command {
    id: DECLINE,
    title: CALL_DECLINE_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`PIN`], which its icon reads for its tooltip.
pub const PIN_COMMAND: Command = Command {
    id: PIN,
    title: CALL_PIN_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The description of [`UNPIN`], which its icon reads for its tooltip.
pub const UNPIN_COMMAND: Command = Command {
    id: UNPIN,
    title: CALL_UNPIN_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: CALL,
    home: Home::ContextPanel,
    description: None,
};

/// The command the pin of `member` runs while `pinned` is the pinned participant: unpin
/// the pinned one, pin any other. A pin acts on one participant, so it runs no verb of the
/// palette, and the launcher reads it here (`ARCH-018`).
#[must_use]
pub fn pin_command(member: Id<User>, pinned: Option<Id<User>>) -> &'static Command {
    if pinned == Some(member) {
        &UNPIN_COMMAND
    } else {
        &PIN_COMMAND
    }
}

/// The command of `verb`, whose description the icon of the verb reads for its tooltip
/// (`MURMURE-730`).
#[must_use]
pub const fn call_command(verb: CallVerb) -> &'static Command {
    match verb {
        CallVerb::Start(_) => &START_CALL_COMMAND,
        CallVerb::Mute => &MUTE_COMMAND,
        CallVerb::Unmute => &UNMUTE_COMMAND,
        CallVerb::CameraOn => &CAMERA_ON_COMMAND,
        CallVerb::CameraOff => &CAMERA_OFF_COMMAND,
        CallVerb::ShareScreen => &SHARE_SCREEN_COMMAND,
        CallVerb::StopSharing => &STOP_SHARING_COMMAND,
        CallVerb::Fill => &FILL_COMMAND,
        CallVerb::Shrink => &SHRINK_COMMAND,
        CallVerb::Participants => &PARTICIPANTS_COMMAND,
        CallVerb::Devices => &DEVICES_COMMAND,
        CallVerb::PreviousPage => &PREVIOUS_PAGE_COMMAND,
        CallVerb::NextPage => &NEXT_PAGE_COMMAND,
        CallVerb::BackToCall => &BACK_TO_CALL_COMMAND,
        CallVerb::HangUp => &HANG_UP_COMMAND,
        CallVerb::Accept => &ACCEPT_COMMAND,
        CallVerb::Decline => &DECLINE_COMMAND,
    }
}

/// The verb the command `id` names, for the palette (`MURMURE-731`). `shown` is the channel
/// the pane shows, which a start calls in. `None` for an id that names no verb of the call: a
/// pin acts on one participant, so the palette runs none.
#[must_use]
pub fn call_verb(id: StaticKey<Commands>, shown: Option<Id<Channel>>) -> Option<CallVerb> {
    let verb = match id {
        START_CALL => CallVerb::Start(shown?),
        MUTE => CallVerb::Mute,
        UNMUTE => CallVerb::Unmute,
        CAMERA_ON => CallVerb::CameraOn,
        CAMERA_OFF => CallVerb::CameraOff,
        SHARE_SCREEN => CallVerb::ShareScreen,
        STOP_SHARING => CallVerb::StopSharing,
        FILL => CallVerb::Fill,
        SHRINK => CallVerb::Shrink,
        PARTICIPANTS => CallVerb::Participants,
        DEVICES => CallVerb::Devices,
        PREVIOUS_PAGE => CallVerb::PreviousPage,
        NEXT_PAGE => CallVerb::NextPage,
        BACK_TO_CALL => CallVerb::BackToCall,
        HANG_UP => CallVerb::HangUp,
        ACCEPT => CallVerb::Accept,
        DECLINE => CallVerb::Decline,
        _ => return None,
    };
    Some(verb)
}
