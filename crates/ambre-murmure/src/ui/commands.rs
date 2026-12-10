//! Murmure's command registry: one `Command` per shortcut the shell routes
//! (the Murmure keyboard spec, `UI-THREAD-019`).
//!
//! A key inside a conversation, such as the up arrow of an empty composer, is
//! the message region's. The region holds the focus it needs. The find chord opens the search of Murmure, as it opens the find of the
//! other applications.
//!
//! The actions of a message are commands of the same table, with no chord
//! (`MURMURE-419`). The menu of a message offers the ones its target allows.

use crate::message::LogicCommand;
use crate::message::{HeldReply, HeldSend, Mention, MessageAt, MurmureCommand, StyleMark};
use ambre_bus::{Authored, Emoji, Instant};
use ambre_commands::{
    CallVerb, Command, FunctionKey, Home, Key, KeyBinding, KeyChar, Keymap, Locale, ModifierKeys,
};
use ambre_core::Byte;
use ambre_core::id::{Channel, Document, Id, Message, User};
use ambre_core::index::Len;
use ambre_core::{Categories, Commands, StaticKey};

use crate::{MessageRef, MurmurePane, Region};

/// Commands that belong to the application shell rather than a channel.
const GENERAL: StaticKey<Categories> = StaticKey::<Categories>::new("general");
/// Moving from one channel to another.
const NAVIGATE: StaticKey<Categories> = StaticKey::<Categories>::new("navigate");
/// The read state of the channels.
const UNREAD: StaticKey<Categories> = StaticKey::<Categories>::new("unread");
/// Finding a message by its words.
const SEARCH_CATEGORY: StaticKey<Categories> = StaticKey::<Categories>::new("search");
/// The actions of one message, offered in its floating menu.
const MESSAGE: StaticKey<Categories> = StaticKey::<Categories>::new("message");

/// Open the command palette, channels first: a UI-only intent the shell
/// intercepts (`CHROME-008`).
pub const PALETTE: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.palette.open");
/// Open the next channel with activity, in sidebar order.
pub const NEXT_ACTIVITY: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.navigate.next_activity");
/// Open the previous channel with activity, in sidebar order.
pub const PREVIOUS_ACTIVITY: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.navigate.previous_activity");
/// Mark every channel of the user read (the Murmure unread spec).
pub const MARK_ALL_READ: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.unread.mark_all_read");
/// Open the search over the loaded segments, on the find chord of every
/// application (the Murmure search spec).
pub const SEARCH: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.search.open");
/// Open the thread of the message the actions are open on.
pub const REPLY: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.reply");
/// Show the channel unread from the message on (the Murmure unread spec).
pub const MARK_UNREAD: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.message.mark_unread");
/// Put the text of the message on the clipboard.
pub const COPY_TEXT: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.copy_text");
/// Load a message of the member into the composer, to send it edited
/// (`MURMURE-203`).
pub const EDIT: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.edit");
/// Delete a message of the member, once a dialog confirms it (`MURMURE-512`).
pub const DELETE: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.delete");
/// Open the emoji picker on the message, to react with the emoji picked
/// (`MURMURE-140`).
pub const REACT: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.react");
/// Join the call of a call message (`MURMURE-411`).
pub const JOIN_CALL: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.join_call");
/// Open the list of the keys Murmure takes (`MURMURE-540`).
pub const KEYS: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.general.keys");

/// The modifiers of the chord of each space of the switcher, with the digit of its rank. This
/// is the one place the chord is chosen. The browser takes Ctrl and a digit (`MURMURE-171`).
/// The switcher and the list of keys show each chord as the command table states it.
pub const SPACE_MODIFIERS: ambre_core::Flags<ModifierKeys> = ModifierKeys::ALT_SHIFT;

/// The chord of the command `id`, as the command table states it: its first binding.
#[must_use]
pub fn chord_of(id: StaticKey<Commands>) -> Option<KeyBinding> {
    COMMANDS
        .iter()
        .find(|c| c.id == id)
        .and_then(|c| c.keybindings.first().copied())
}

/// Show the space of each rank of the switcher, the first nine (`MURMURE-712`).
pub const SHOW_SPACE: [StaticKey<Commands>; 9] = [
    StaticKey::<Commands>::new("murmure.navigate.space_1"),
    StaticKey::<Commands>::new("murmure.navigate.space_2"),
    StaticKey::<Commands>::new("murmure.navigate.space_3"),
    StaticKey::<Commands>::new("murmure.navigate.space_4"),
    StaticKey::<Commands>::new("murmure.navigate.space_5"),
    StaticKey::<Commands>::new("murmure.navigate.space_6"),
    StaticKey::<Commands>::new("murmure.navigate.space_7"),
    StaticKey::<Commands>::new("murmure.navigate.space_8"),
    StaticKey::<Commands>::new("murmure.navigate.space_9"),
];

const SHOW_SPACE_1_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 1",
    fr: "Afficher l'espace 1",
};
const SHOW_SPACE_2_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 2",
    fr: "Afficher l'espace 2",
};
const SHOW_SPACE_3_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 3",
    fr: "Afficher l'espace 3",
};
const SHOW_SPACE_4_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 4",
    fr: "Afficher l'espace 4",
};
const SHOW_SPACE_5_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 5",
    fr: "Afficher l'espace 5",
};
const SHOW_SPACE_6_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 6",
    fr: "Afficher l'espace 6",
};
const SHOW_SPACE_7_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 7",
    fr: "Afficher l'espace 7",
};
const SHOW_SPACE_8_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 8",
    fr: "Afficher l'espace 8",
};
const SHOW_SPACE_9_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 9",
    fr: "Afficher l'espace 9",
};

const PALETTE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Command palette",
    fr: "Palette de commandes",
};

const NEXT_ACTIVITY_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Next channel with activity",
    fr: "Canal actif suivant",
};

const PREVIOUS_ACTIVITY_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Previous channel with activity",
    fr: "Canal actif pr\u{e9}c\u{e9}dent",
};

const MARK_ALL_READ_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Mark everything read",
    fr: "Tout marquer comme lu",
};

pub(crate) const SEARCH_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Search messages",
    fr: "Rechercher dans les messages",
};

const REPLY_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Reply in thread",
    fr: "R\u{e9}pondre dans le fil",
};

const MARK_UNREAD_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Mark unread",
    fr: "Marquer comme non lu",
};

const REACT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Add reaction",
    fr: "Ajouter une r\u{e9}action",
};

const COPY_TEXT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Copy text",
    fr: "Copier le texte",
};

const EDIT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Edit message",
    fr: "Modifier le message",
};

pub(crate) const DELETE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Delete message",
    fr: "Supprimer le message",
};

const JOIN_CALL_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Join call",
    fr: "Rejoindre l'appel",
};

pub(crate) const KEYS_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Keyboard shortcuts",
    fr: "Raccourcis clavier",
};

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

/// Every command Murmure contributes, described once.
pub const COMMANDS: &[Command] = &[
    Command {
        id: PALETTE,
        title: PALETTE_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::K)],
        category: GENERAL,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: NEXT_ACTIVITY,
        title: NEXT_ACTIVITY_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(ModifierKeys::ALT_SHIFT, Key::ArrowDown)],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: PREVIOUS_ACTIVITY,
        title: PREVIOUS_ACTIVITY_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(ModifierKeys::ALT_SHIFT, Key::ArrowUp)],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: MARK_ALL_READ,
        title: MARK_ALL_READ_TITLE,
        icon: None,
        // Not Shift+Escape: Chrome opens its task manager on it, and the
        // page never sees the key.
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            ModifierKeys::ALT_SHIFT,
            Key::Char(KeyChar::A),
        )],
        category: UNREAD,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SEARCH,
        title: SEARCH_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::F)],
        category: SEARCH_CATEGORY,
        home: Home::ContextPanel,
        description: None,
    },
    // No chord: the keymap matches the character a key types, and Ctrl+/
    // needs Shift on a French keyboard. The palette reaches it.
    Command {
        id: KEYS,
        title: KEYS_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: GENERAL,
        home: Home::AvatarMenu,
        description: None,
    },
    // The actions of a message take no chord: a chord needs a message to
    // act on, and the keyboard reaches them through the focused one.
    Command {
        id: JOIN_CALL,
        title: JOIN_CALL_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: REPLY,
        title: REPLY_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: REACT,
        title: REACT_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: MARK_UNREAD,
        title: MARK_UNREAD_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: COPY_TEXT,
        title: COPY_TEXT_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextMenu,
        description: None,
    },
    Command {
        id: EDIT,
        title: EDIT_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: DELETE,
        title: DELETE_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    // The space of each rank of the switcher, on Alt+Shift and its digit: the browser takes
    // Ctrl and a digit (the Murmure keyboard spec, `MURMURE-171`). The shell reads the digit
    // from the key, so a French keyboard reaches it too.
    Command {
        id: SHOW_SPACE[0],
        title: SHOW_SPACE_1_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('1')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[1],
        title: SHOW_SPACE_2_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('2')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[2],
        title: SHOW_SPACE_3_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('3')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[3],
        title: SHOW_SPACE_4_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('4')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[4],
        title: SHOW_SPACE_5_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('5')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[5],
        title: SHOW_SPACE_6_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('6')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[6],
        title: SHOW_SPACE_7_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('7')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[7],
        title: SHOW_SPACE_8_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('8')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[8],
        title: SHOW_SPACE_9_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('9')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    // The verbs on the call take no chord: a chord would act on a call the page may not hold.
    START_CALL_COMMAND,
    MUTE_COMMAND,
    UNMUTE_COMMAND,
    CAMERA_ON_COMMAND,
    CAMERA_OFF_COMMAND,
    SHARE_SCREEN_COMMAND,
    STOP_SHARING_COMMAND,
    FILL_COMMAND,
    SHRINK_COMMAND,
    PARTICIPANTS_COMMAND,
    DEVICES_COMMAND,
    PREVIOUS_PAGE_COMMAND,
    NEXT_PAGE_COMMAND,
    BACK_TO_CALL_COMMAND,
    HANG_UP_COMMAND,
    ACCEPT_COMMAND,
    DECLINE_COMMAND,
    PIN_COMMAND,
    UNPIN_COMMAND,
];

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

ambre_core::define_flag! {
    /// Who wrote a message the actions are open on.
    pub enum Writer {
        /// A member wrote it.
        Member,
        /// The channel wrote it: a notice, which takes no reply and no
        /// reaction.
        Channel,
    }
}

/// The message the actions are open on, as the view found it under the
/// pointer (the Murmure message list spec).
///
/// `Debug` prints the length of the text alone: it is plaintext a member
/// wrote.
#[derive(Clone, PartialEq)]
pub struct MessageTarget {
    /// The channel the message lies in.
    pub channel: Id<Channel>,
    /// Where it lies: a segment of the channel, or the thread of a root.
    pub at: MessageAt,
    /// The message.
    pub message: Id<Message>,
    /// The member who wrote it.
    pub author: Id<User>,
    /// Its text, empty for a deleted message or a notice.
    pub text: String,
    /// Who its text names, as the list holds them.
    pub mentions: Vec<Mention>,
    /// How its runs read, as the list holds them.
    pub styles: Vec<StyleMark>,
    /// Who wrote the message: a member, or the channel as a notice.
    pub writer: Writer,
    /// Whether the message reads deleted already.
    pub deleted: crate::message::Deletion,
    /// Where a long press held, in the pixels of the region's canvas. `None`
    /// for a right-click, whose event places the menu itself.
    pub pressed: Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>,
    /// The id of the canvas the region paints.
    pub canvas: ambre_core::StaticKey<ambre_core::Canvases>,
    /// The thread a reply also sent to the channel came from, `None` on any
    /// other message (`MURMURE-533`).
    pub from_thread: Option<FromThread>,
    /// The call of a call message, `None` on any other message (`MURMURE-411`).
    pub call: Option<crate::message::CallView>,
}

impl std::fmt::Debug for MessageTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageTarget")
            .field("channel", &self.channel)
            .field("at", &self.at)
            .field("message", &self.message)
            .field("author", &self.author)
            .field("text", &Len::<Byte>::of(self.text.len()))
            .field("mentions", &self.mentions.len())
            .field("styles", &self.styles.len())
            .field("writer", &self.writer)
            .field("deleted", &self.deleted)
            .field("call", &self.call)
            .field("pressed", &self.pressed)
            .field("canvas", &self.canvas)
            .field("from_thread", &self.from_thread)
            .finish()
    }
}

/// Where the root of the thread a copy came from lies, as the list holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FromThread {
    /// In a segment the list holds.
    Root(MessageRef),
    /// In a segment the list has not loaded. The copy names its thread
    /// document, whose header names the segment to load down to.
    Unloaded(Id<Document>),
}

/// What an action of a message asks the page to do.
///
/// `Debug` prints the length of the text a copy carries alone.
#[derive(Clone)]
pub enum MessageAction {
    /// Show this pane.
    Open(MurmurePane),
    /// Send this command to the Logic thread.
    Send(LogicCommand),
    /// Put this text on the clipboard.
    Copy(String),
    /// Ask the member to confirm this deletion before it is sent.
    ConfirmDelete(PendingDelete),
    /// Load this message into the composer of its channel or its thread.
    Edit(PendingEdit),
    /// Open the emoji picker, whose pick reacts to this message.
    React(PendingReaction),
    /// Join this call of this channel, from its call message (`MURMURE-411`). The page joins
    /// it, and the Logic thread hears nothing of the join, so no read cursor moves
    /// (`MURMURE-413`).
    JoinCall {
        call: Id<ambre_core::id::Call>,
        channel: Id<Channel>,
    },
}

impl std::fmt::Debug for MessageAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open(pane) => f.debug_tuple("Open").field(pane).finish(),
            Self::Send(command) => f.debug_tuple("Send").field(command).finish(),
            Self::Copy(text) => f
                .debug_tuple("Copy")
                .field(&Len::<Byte>::of(text.len()))
                .finish(),
            Self::ConfirmDelete(delete) => f.debug_tuple("ConfirmDelete").field(delete).finish(),
            Self::Edit(edit) => f.debug_tuple("Edit").field(edit).finish(),
            Self::React(reaction) => f.debug_tuple("React").field(reaction).finish(),
            Self::JoinCall { call, channel } => f
                .debug_struct("JoinCall")
                .field("call", call)
                .field("channel", channel)
                .finish(),
        }
    }
}

/// A message the emoji picker reacts to, once an emoji is picked
/// (`MURMURE-140`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingReaction {
    /// The channel the message lies in.
    pub channel: Id<Channel>,
    /// Where it lies: a segment of the channel, or the thread of a root.
    pub at: MessageAt,
    /// The message.
    pub message: Id<Message>,
}

impl PendingReaction {
    /// The command that reacts with `emoji`, stamped `now` by the view
    /// (`MURMURE-092`).
    pub fn command(self, emoji: Emoji, now: Instant<Authored>) -> LogicCommand {
        LogicCommand::Channel {
            channel_id: self.channel,
            command: MurmureCommand::React {
                at: self.at,
                message: self.message,
                emoji,
                now,
            },
        }
    }
}

/// What the emoji picker is open for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picking {
    /// The composer of a region, which inserts the pick at its caret
    /// (`MURMURE-139`).
    Composer { region: Region },
    /// A message, which the pick reacts to (`MURMURE-140`).
    Reaction(PendingReaction),
}

/// A message the member asked to edit, which the composer of its channel
/// loads (`MURMURE-203`).
///
/// `Debug` prints the length of the text alone.
#[derive(Clone, PartialEq, Eq)]
pub struct PendingEdit {
    /// The channel the message lies in.
    pub channel: Id<Channel>,
    /// Where it lies. A reply loads into the composer of its thread.
    pub at: MessageAt,
    /// The message.
    pub message: Id<Message>,
    /// Its text as the list holds it.
    pub text: String,
    /// Who that text names.
    pub mentions: Vec<Mention>,
    /// How its runs read.
    pub styles: Vec<StyleMark>,
}

impl std::fmt::Debug for PendingEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingEdit")
            .field("channel", &self.channel)
            .field("at", &self.at)
            .field("message", &self.message)
            .field("text", &Len::<Byte>::of(self.text.len()))
            .field("mentions", &self.mentions.len())
            .field("styles", &self.styles.len())
            .finish()
    }
}

/// A deletion the member asked for and has not confirmed yet
/// (`MURMURE-512`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingDelete {
    /// The channel the message lies in.
    pub channel: Id<Channel>,
    /// Where it lies: a segment of the channel, or the thread of a root.
    pub at: MessageAt,
    /// The message.
    pub message: Id<Message>,
}

impl PendingDelete {
    /// The command that deletes the message, stamped `now` by the view
    /// (`MURMURE-087`).
    pub fn command(self, now: Instant<Authored>) -> LogicCommand {
        LogicCommand::Channel {
            channel_id: self.channel,
            command: MurmureCommand::DeleteMessage {
                at: self.at,
                message: self.message,
                now,
            },
        }
    }
}

/// An `@channel` the Logic thread holds until its author answers the
/// question (`MURMURE-557`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedAll {
    /// The channel the send writes in.
    pub channel: Id<Channel>,
    /// How many members the channel holds, as the question says.
    pub members: ambre_core::Count<ambre_core::Members>,
    /// The draft, and the thread it answers for a reply.
    pub held: HeldSend,
}

impl AskedAll {
    /// The send again, confirmed and stamped `now` by the view
    /// (`MURMURE-557`).
    pub fn command(self, now: Instant<Authored>) -> LogicCommand {
        let HeldSend {
            draft,
            attachments,
            reply,
        } = self.held;
        let command = match reply {
            None => MurmureCommand::SendMessage {
                draft,
                attachments,
                now,
                confirmed: crate::message::Confirmation::Confirmed,
            },
            Some(HeldReply {
                root,
                also_in_channel,
            }) => MurmureCommand::Reply {
                root,
                draft,
                attachments,
                also_in_channel,
                now,
                confirmed: crate::message::Confirmation::Confirmed,
            },
        };
        LogicCommand::Channel {
            channel_id: self.channel,
            command,
        }
    }

    /// The region that takes the send back: the thread's for a reply.
    pub fn region(&self) -> Region {
        if self.held.reply.is_some() {
            Region::Thread
        } else {
            Region::Channel
        }
    }
}

/// The question an `@channel` past the member threshold asks.
pub fn asked_all_title(members: ambre_core::Count<ambre_core::Members>) -> String {
    ambre_commands::trf!(
        "Notify all {} members of this channel?",
        "Notifier les {} membres de ce canal\u{a0}?",
        members.get()
    )
}

/// The actions offered on `target` to the member `me`, in menu order. A
/// notice takes no reply, a reply takes no thread of its own, and a message
/// with no text no copy. Only the author deletes or edits a message. A reply
/// is edited in the composer of its thread (`MURMURE-526`).
pub fn message_actions(target: &MessageTarget, me: Option<Id<User>>) -> Vec<StaticKey<Commands>> {
    let in_channel = matches!(target.at, MessageAt::Segment(_));
    let by_member = target.writer == Writer::Member;
    let mut ids = Vec::with_capacity(7);
    // A call that ended offers no join (`MURMURE-412`).
    if in_channel
        && target.deleted == crate::message::Deletion::Live
        && target.call.as_ref().is_some_and(|view| !view.has_ended())
    {
        ids.push(JOIN_CALL);
    }
    if in_channel && by_member {
        ids.push(REPLY);
    }
    if by_member && target.deleted == crate::message::Deletion::Live {
        ids.push(REACT);
    }
    if in_channel {
        ids.push(MARK_UNREAD);
    }
    if !target.text.is_empty() {
        ids.push(COPY_TEXT);
    }
    let own =
        me == Some(target.author) && by_member && target.deleted == crate::message::Deletion::Live;
    if own {
        ids.extend([EDIT, DELETE]);
    }
    ids
}

/// What the action `id` does on `target` for the member `me`. `None` for an
/// id it does not offer there.
pub fn message_action(
    id: StaticKey<Commands>,
    target: &MessageTarget,
    me: Option<Id<User>>,
) -> Option<MessageAction> {
    if !message_actions(target, me).contains(&id) {
        return None;
    }
    let segment = match target.at {
        MessageAt::Segment(segment) => Some(segment),
        MessageAt::Thread(_) => None,
    };
    match id {
        // A copy opens the thread it came from (`MURMURE-533`). Its root
        // unloaded, Logic loads the segments down to it first, then answers
        // with the root (`MURMURE-545`).
        REPLY => match target.from_thread {
            Some(FromThread::Unloaded(thread)) => {
                Some(MessageAction::Send(LogicCommand::Channel {
                    channel_id: target.channel,
                    command: MurmureCommand::SeekRoot { thread },
                }))
            }
            Some(FromThread::Root(root)) => Some(MessageAction::Open(MurmurePane::Thread {
                channel: target.channel,
                root,
            })),
            None => Some(MessageAction::Open(MurmurePane::Thread {
                channel: target.channel,
                root: MessageRef {
                    segment: segment?,
                    message: target.message,
                },
            })),
        },
        MARK_UNREAD => Some(MessageAction::Send(LogicCommand::Channel {
            channel_id: target.channel,
            command: MurmureCommand::MarkUnread {
                segment: segment?,
                message: target.message,
            },
        })),
        REACT => Some(MessageAction::React(PendingReaction {
            channel: target.channel,
            at: target.at,
            message: target.message,
        })),
        COPY_TEXT => Some(MessageAction::Copy(target.text.clone())),
        JOIN_CALL => target.call.as_ref().map(|view| MessageAction::JoinCall {
            call: view.call,
            channel: target.channel,
        }),
        DELETE => Some(MessageAction::ConfirmDelete(PendingDelete {
            channel: target.channel,
            at: target.at,
            message: target.message,
        })),
        EDIT => Some(MessageAction::Edit(PendingEdit {
            channel: target.channel,
            at: target.at,
            message: target.message,
            text: target.text.clone(),
            mentions: target.mentions.clone(),
            styles: target.styles.clone(),
        })),
        _ => None,
    }
}

/// Bind every chord of the table: the shell routes each one.
pub fn bind_keys(keymap: &mut Keymap) {
    keymap.bind_table(COMMANDS);
}

/// Where a key of the list acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPlace {
    /// Anywhere in Murmure: a chord of the command table.
    Anywhere,
    /// The message list of a channel.
    List,
    /// The message list of a thread.
    ThreadList,
    /// The composer of a channel or of a thread.
    Composer,
    /// The composer of a thread alone.
    ThreadComposer,
}

impl KeyPlace {
    /// The words the list shows for the place.
    pub fn words(self) -> &'static str {
        match self {
            Self::Anywhere => ambre_commands::tr!("Anywhere", "Partout"),
            Self::List => ambre_commands::tr!("The message list", "La liste des messages"),
            Self::ThreadList => ambre_commands::tr!("The list of a thread", "La liste d'un fil"),
            Self::Composer => ambre_commands::tr!("The composer", "La zone de saisie"),
            Self::ThreadComposer => {
                ambre_commands::tr!("The composer of a thread", "La zone de saisie d'un fil")
            }
        }
    }
}

/// One key a region takes, which the shell never sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionKey {
    /// The key and its modifiers.
    pub keys: KeyBinding,
    /// What it does.
    pub action: ambre_commands::TitleWords,
    /// Where it acts.
    pub place: KeyPlace,
}

const fn region_key(
    keys: KeyBinding,
    action: ambre_commands::TitleWords,
    place: KeyPlace,
) -> RegionKey {
    RegionKey {
        keys,
        action,
        place,
    }
}

/// The key that, with the primary modifier, opens the emoji picker on the
/// composer (`MURMURE-139`).
pub const EMOJI_KEY: KeyBinding = KeyBinding::primary(KeyChar::new(';'));

/// The keys inside a conversation, one row each (the Murmure keyboard spec).
pub const REGION_KEYS: &[RegionKey] = &[
    region_key(
        KeyBinding::shift(Key::PageUp),
        ambre_commands::words!(
            "Jump to the first unread message",
            "Aller au premier message non lu"
        ),
        KeyPlace::List,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::NONE, Key::Escape),
        ambre_commands::words!("Mark the channel read", "Marquer le canal comme lu"),
        KeyPlace::List,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::NONE, Key::Escape),
        ambre_commands::words!("Close the thread", "Fermer le fil"),
        KeyPlace::ThreadList,
    ),
    region_key(
        KeyBinding::shift(Key::F(FunctionKey::F10)),
        ambre_commands::words!(
            "Open the actions of the focused message",
            "Ouvrir les actions du message s\u{e9}lectionn\u{e9}"
        ),
        KeyPlace::List,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::NONE, Key::Enter),
        ambre_commands::words!("Send", "Envoyer"),
        KeyPlace::Composer,
    ),
    region_key(
        KeyBinding::shift(Key::Enter),
        ambre_commands::words!("Break the line", "Aller \u{e0} la ligne"),
        KeyPlace::Composer,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::NONE, Key::ArrowUp),
        ambre_commands::words!(
            "Edit your last message, from an empty composer",
            "Modifier votre dernier message, depuis une zone de saisie vide"
        ),
        KeyPlace::Composer,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::NONE, Key::Escape),
        ambre_commands::words!("Cancel the edit", "Annuler la modification"),
        KeyPlace::Composer,
    ),
    // Unshifted on a QWERTY and on a French keyboard alike, and a chord no
    // browser services.
    region_key(
        EMOJI_KEY,
        ambre_commands::words!("Insert an emoji", "Ins\u{e9}rer un emoji"),
        KeyPlace::Composer,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::ALT, Key::Enter),
        ambre_commands::words!(
            "Also send the reply to the channel",
            "Envoyer aussi la r\u{e9}ponse dans le canal"
        ),
        KeyPlace::ThreadComposer,
    ),
];

/// One row of the list of keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRow {
    /// The key and its modifiers.
    pub keys: KeyBinding,
    /// What it does.
    pub action: String,
    /// Where it acts.
    pub place: KeyPlace,
}

/// The list of keys: each chord of the command table, then each key of a
/// conversation (`MURMURE-540`). Both come from their one table.
pub fn key_list(locale: &Locale) -> Vec<KeyRow> {
    let chords = COMMANDS.iter().flat_map(|command| {
        command.keybindings.iter().map(|keys| KeyRow {
            keys: *keys,
            action: command.title.pick(locale).into_string(),
            place: KeyPlace::Anywhere,
        })
    });
    let region = REGION_KEYS.iter().map(|key| KeyRow {
        keys: key.keys,
        action: key.action.pick(locale).into_string(),
        place: key.place,
    });
    chords.chain(region).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::ReplyEcho;
    use ambre_commands::shared;
    use ambre_core::Flag as _;
    use ambre_core::id::Segment;

    /// A live call message of `call` in a segment, whose call the relay seats `members` in.
    fn call_target(
        call: Id<ambre_core::id::Call>,
        members: Option<ambre_bus::CallMembers>,
    ) -> MessageTarget {
        let mut target = target(MessageAt::Segment(Id::<Segment>::mint()), "", false);
        target.deleted = crate::message::Deletion::Live;
        target.call = Some(crate::message::CallView {
            call,
            end: crate::message::CallEnd::Open,
            members,
        });
        target
    }

    /// `MURMURE-411`, `MURMURE-413`: a live call message offers Join call first. The action
    /// names its call and its channel for the page to join. It carries no command of the
    /// Logic thread, so no read cursor moves.
    #[test]
    fn a_live_call_message_offers_a_join_of_its_call() {
        let call = Id::<ambre_core::id::Call>::mint();
        let shown = call_target(call, None);
        assert_eq!(message_actions(&shown, None).first(), Some(&JOIN_CALL));
        match message_action(JOIN_CALL, &shown, None) {
            Some(MessageAction::JoinCall {
                call: joined,
                channel,
            }) => {
                assert_eq!((joined, channel), (call, shown.channel));
            }
            other => panic!("no join: {other:?}"),
        }
        let live = call_target(call, Some(ambre_bus::CallMembers::Live(Vec::new())));
        assert!(message_actions(&live, None).contains(&JOIN_CALL));
        let plain = target(MessageAt::Segment(Id::<Segment>::mint()), "hi", false);
        assert!(!message_actions(&plain, None).contains(&JOIN_CALL));
    }

    /// `MURMURE-412`: a call whose end is written, or that the relay holds no state of, offers
    /// no join.
    #[test]
    fn a_call_that_ended_offers_no_join() {
        let call = Id::<ambre_core::id::Call>::mint();
        let gone = call_target(call, Some(ambre_bus::CallMembers::Gone));
        assert!(!message_actions(&gone, None).contains(&JOIN_CALL));
        assert!(message_action(JOIN_CALL, &gone, None).is_none());
        let mut written = call_target(call, None);
        if let Some(view) = written.call.as_mut() {
            view.end = crate::message::CallEnd::Written;
        }
        assert!(!message_actions(&written, None).contains(&JOIN_CALL));
    }

    fn target(at: MessageAt, text: &str, notice: bool) -> MessageTarget {
        MessageTarget {
            channel: Id::<Channel>::mint(),
            at,
            message: Id::<Message>::mint(),
            author: Id::<User>::mint(),
            text: text.to_owned(),
            mentions: Vec::new(),
            styles: Vec::new(),
            writer: Writer::from_bool(notice),
            deleted: crate::message::Deletion::from_bool(text.is_empty()),
            pressed: None,
            canvas: ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT,
            from_thread: None,
            call: None,
        }
    }

    /// A target, an edit and a copy each debug the length of the text alone.
    /// A message is plaintext.
    #[test]
    fn a_message_text_debugs_its_length_alone() {
        let target = target(
            MessageAt::Segment(Id::<Segment>::mint()),
            "secret words",
            false,
        );
        let edit = PendingEdit {
            channel: target.channel,
            at: target.at,
            message: target.message,
            text: target.text.clone(),
            mentions: Vec::new(),
            styles: Vec::new(),
        };
        let send = MessageAction::Send(LogicCommand::Channel {
            channel_id: target.channel,
            command: MurmureCommand::EditMessage {
                at: target.at,
                message: target.message,
                draft: crate::message::MessageDraft {
                    text: target.text.clone(),
                    mentions: Vec::new(),
                    styles: Vec::new(),
                },
                now: Instant::<Authored>::default(),
            },
        });
        let shown = [
            (format!("{target:?}"), "text: ByteCount(12)"),
            (format!("{edit:?}"), "text: ByteCount(12)"),
            (
                format!("{:?}", MessageAction::Copy(target.text.clone())),
                "Copy(ByteCount(12))",
            ),
            (format!("{send:?}"), "text: 12 chars"),
        ];
        for (shown, length) in shown {
            assert!(!shown.contains("secret"), "{shown}");
            assert!(shown.contains(length), "{shown}");
        }
    }

    /// The answer to the `@channel` question sends the held draft again,
    /// confirmed, to the channel or the thread it was for (`MURMURE-557`).
    #[test]
    fn a_confirmed_at_channel_sends_the_held_draft_again() {
        let channel = Id::<Channel>::mint();
        let draft = crate::message::MessageDraft {
            text: "@channel hi".to_owned(),
            mentions: Vec::new(),
            styles: Vec::new(),
        };
        let asked = AskedAll {
            channel,
            members: ambre_core::Count::<ambre_core::Members>::new(12),
            held: HeldSend {
                draft: draft.clone(),
                attachments: Vec::new(),
                reply: None,
            },
        };
        assert_eq!(asked.region(), Region::Channel);
        assert!(matches!(
            asked.clone().command(Instant::<Authored>::new(7)),
            LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::SendMessage { draft: d, now, confirmed: crate::message::Confirmation::Confirmed, .. },
            } if channel_id == channel && d == draft && now.get() == 7
        ));
        let root = Id::<Message>::mint();
        let reply = AskedAll {
            held: HeldSend {
                draft: draft.clone(),
                attachments: Vec::new(),
                reply: Some(HeldReply {
                    root,
                    also_in_channel: ReplyEcho::AlsoInChannel,
                }),
            },
            ..asked
        };
        assert_eq!(reply.region(), Region::Thread);
        assert!(matches!(
            reply.command(Instant::<Authored>::new(8)),
            LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::Reply {
                    root: r,
                    draft: d,
                    attachments: a,
                    also_in_channel: ReplyEcho::AlsoInChannel,
                    now,
                    confirmed: crate::message::Confirmation::Confirmed,
                },
            } if channel_id == channel && r == root && d == draft && a.is_empty() && now.get() == 8
        ));
        assert_eq!(
            asked_all_title(ambre_core::Count::<ambre_core::Members>::new(12)),
            "Notify all 12 members of this channel?"
        );
    }

    /// Every action of a message is a command of the table, so the menu,
    /// the palette and a chord reach the same entry (`MURMURE-419`).
    #[test]
    fn every_action_of_a_message_is_a_command_of_the_table() {
        let full = target(MessageAt::Segment(Id::<Segment>::mint()), "hi", false);
        let ids = message_actions(&full, Some(full.author));
        assert_eq!(ids, [REPLY, REACT, MARK_UNREAD, COPY_TEXT, EDIT, DELETE]);
        for id in ids {
            assert!(
                ambre_commands::find(COMMANDS, id).is_some(),
                "{}",
                id.as_str()
            );
        }
    }

    /// A notice takes no reply, a reply in a thread neither a thread nor a
    /// cursor, and a message with no text no copy (`MURMURE-419`).
    #[test]
    fn the_actions_follow_the_message() {
        let segment = MessageAt::Segment(Id::<Segment>::mint());
        let notice = target(segment, "joined", true);
        assert_eq!(message_actions(&notice, None), [MARK_UNREAD, COPY_TEXT]);
        let reply = target(MessageAt::Thread(Id::<Message>::mint()), "one", false);
        assert_eq!(message_actions(&reply, None), [REACT, COPY_TEXT]);
        let deleted = target(segment, "", false);
        assert_eq!(message_actions(&deleted, None), [REPLY, MARK_UNREAD]);
        assert!(message_action(REPLY, &reply, None).is_none(), "not offered");
        let not_one = message_action(SEARCH, &deleted, None);
        assert!(not_one.is_none(), "not an action");
    }

    /// The reply action on a copy opens the thread it came from, never one
    /// of its own (`MURMURE-533`). A copy whose root is not loaded asks
    /// Logic to seek it (`MURMURE-545`).
    #[test]
    fn the_reply_on_a_copy_opens_the_thread_it_came_from() {
        let segment = MessageAt::Segment(Id::<Segment>::mint());
        let mut copy = target(segment, "ok", false);
        let root = MessageRef {
            segment: Id::<Segment>::mint(),
            message: Id::<Message>::mint(),
        };
        copy.from_thread = Some(FromThread::Root(root));
        let Some(MessageAction::Open(MurmurePane::Thread { channel, root: at })) =
            message_action(REPLY, &copy, None)
        else {
            panic!("the reply opens a thread");
        };
        assert_eq!((channel, at), (copy.channel, root));
        let thread = Id::<Document>::mint();
        copy.from_thread = Some(FromThread::Unloaded(thread));
        assert_eq!(
            message_actions(&copy, None),
            [REPLY, REACT, MARK_UNREAD, COPY_TEXT]
        );
        let Some(MessageAction::Send(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::SeekRoot { thread: sought },
        })) = message_action(REPLY, &copy, None)
        else {
            panic!("the reply seeks the root");
        };
        assert_eq!((channel_id, sought), (copy.channel, thread));
    }

    /// Only the author is offered the deletion of a message, in a channel or
    /// in a thread. A notice and a message deleted already offer none.
    /// The action asks for a confirmation, and sends nothing (`MURMURE-512`).
    #[test]
    fn only_the_author_deletes_a_message_and_only_once_confirmed() {
        let segment = MessageAt::Segment(Id::<Segment>::mint());
        let own = target(segment, "hi", false);
        let me = Some(own.author);
        assert_eq!(message_actions(&own, None).last(), Some(&COPY_TEXT));
        let other = Some(Id::<User>::mint());
        assert!(
            !message_actions(&own, other).contains(&DELETE),
            "not theirs"
        );
        let reply = target(MessageAt::Thread(Id::<Message>::mint()), "one", false);
        let reply_ids = message_actions(&reply, Some(reply.author));
        assert_eq!(reply_ids, [REACT, COPY_TEXT, EDIT, DELETE]);
        let notice = target(segment, "joined", true);
        let notice_ids = message_actions(&notice, Some(notice.author));
        assert!(!notice_ids.contains(&DELETE), "a notice");
        let gone = target(segment, "", false);
        let gone_ids = message_actions(&gone, Some(gone.author));
        assert!(!gone_ids.contains(&DELETE), "deleted already");

        let Some(MessageAction::ConfirmDelete(pending)) = message_action(DELETE, &own, me) else {
            panic!("delete asks for a confirmation");
        };
        let asked = PendingDelete {
            channel: own.channel,
            at: own.at,
            message: own.message,
        };
        assert_eq!(pending, asked);
        let now = Instant::<Authored>::new(1_700_000_000_000);
        let LogicCommand::Channel {
            channel_id,
            command:
                MurmureCommand::DeleteMessage {
                    at,
                    message,
                    now: t,
                },
        } = pending.command(now)
        else {
            panic!("the confirmation deletes the message");
        };
        assert_eq!(
            (channel_id, at, message, t),
            (own.channel, own.at, own.message, now)
        );
    }

    /// Only the author is offered the edit of a message, in the channel and
    /// in a thread. The action hands the message to the composer and sends
    /// nothing (`MURMURE-203`, `MURMURE-526`).
    #[test]
    fn only_the_author_edits_a_message_or_a_reply() {
        let segment = MessageAt::Segment(Id::<Segment>::mint());
        let own = target(segment, "hi", false);
        let me = Some(own.author);
        assert!(!message_actions(&own, Some(Id::<User>::mint())).contains(&EDIT));
        let reply = target(MessageAt::Thread(Id::<Message>::mint()), "one", false);
        let Some(MessageAction::Edit(of_reply)) = message_action(EDIT, &reply, Some(reply.author))
        else {
            panic!("a reply is edited in its thread");
        };
        assert_eq!((of_reply.at, of_reply.message), (reply.at, reply.message));
        let others = message_actions(&reply, Some(Id::<User>::mint()));
        assert!(!others.contains(&EDIT), "nor another member's reply");
        let notice = target(segment, "joined", true);
        assert!(!message_actions(&notice, Some(notice.author)).contains(&EDIT));
        let gone = target(segment, "", false);
        assert!(!message_actions(&gone, Some(gone.author)).contains(&EDIT));

        let Some(MessageAction::Edit(pending)) = message_action(EDIT, &own, me) else {
            panic!("edit loads the composer");
        };
        let asked = PendingEdit {
            channel: own.channel,
            at: own.at,
            message: own.message,
            text: "hi".to_owned(),
            mentions: Vec::new(),
            styles: Vec::new(),
        };
        assert_eq!(pending, asked);
    }

    /// Reply opens the thread of the message, mark unread sends the cursor
    /// back to it, and copy hands its text over (`MURMURE-419`).
    #[test]
    fn each_action_does_what_its_title_says() {
        let segment = Id::<Segment>::mint();
        let target = target(MessageAt::Segment(segment), "hi", false);
        let root = MessageRef {
            segment,
            message: target.message,
        };
        let Some(MessageAction::Open(MurmurePane::Thread { channel, root: at })) =
            message_action(REPLY, &target, None)
        else {
            panic!("reply opens a thread");
        };
        assert_eq!((channel, at), (target.channel, root));
        let Some(MessageAction::Send(LogicCommand::Channel {
            channel_id,
            command:
                MurmureCommand::MarkUnread {
                    segment: s,
                    message,
                },
        })) = message_action(MARK_UNREAD, &target, None)
        else {
            panic!("mark unread sends the cursor back");
        };
        assert_eq!(
            (channel_id, s, message),
            (target.channel, segment, target.message)
        );
        let Some(MessageAction::Copy(text)) = message_action(COPY_TEXT, &target, None) else {
            panic!("copy hands the text over");
        };
        assert_eq!(text, "hi");
        let Some(MessageAction::React(pending)) = message_action(REACT, &target, None) else {
            panic!("react opens the picker");
        };
        let LogicCommand::Channel {
            channel_id,
            command:
                MurmureCommand::React {
                    at,
                    message,
                    emoji,
                    now,
                },
        } = pending.command(
            ambre_bus::Emoji::from("\u{1F680}"),
            Instant::<Authored>::new(9),
        )
        else {
            panic!("a pick reacts to the message");
        };
        assert_eq!(
            (channel_id, at, message, emoji.as_str(), now),
            (
                target.channel,
                MessageAt::Segment(segment),
                target.message,
                "\u{1F680}",
                Instant::<Authored>::new(9)
            )
        );
    }

    /// Each verb of the call has one command, and that command names the verb back. The
    /// palette then runs what the icon runs (`MURMURE-730`, `MURMURE-731`).
    #[test]
    fn each_call_command_names_one_verb_and_back() {
        let channel = Id::<Channel>::mint();
        let verbs = [
            CallVerb::Start(channel),
            CallVerb::Mute,
            CallVerb::Unmute,
            CallVerb::CameraOn,
            CallVerb::CameraOff,
            CallVerb::ShareScreen,
            CallVerb::StopSharing,
            CallVerb::Fill,
            CallVerb::Shrink,
            CallVerb::Participants,
            CallVerb::Devices,
            CallVerb::PreviousPage,
            CallVerb::NextPage,
            CallVerb::BackToCall,
            CallVerb::HangUp,
            CallVerb::Accept,
            CallVerb::Decline,
        ];
        for verb in verbs {
            let command = call_command(verb);
            assert!(
                ambre_commands::find(COMMANDS, command.id).is_some(),
                "{verb:?}"
            );
            assert_eq!(call_verb(command.id, Some(channel)), Some(verb));
        }
        assert_eq!(
            call_verb(START_CALL, None),
            None,
            "no channel shown, no start"
        );
        assert_eq!(
            call_verb(PIN, Some(channel)),
            None,
            "a pin needs a participant"
        );
        assert_eq!(call_verb(UNPIN, Some(channel)), None);
        assert!(ambre_commands::find(COMMANDS, PIN).is_some());
        assert!(ambre_commands::find(COMMANDS, UNPIN).is_some());
    }

    /// Each command is described once, with a title in every locale, a
    /// group, no blank icon and no chord another command holds.
    /// Every shortcut is therefore one command of the table (`MURMURE-170`).
    #[test]
    fn the_table_has_no_defect() {
        assert_eq!(ambre_commands::table_defects(COMMANDS), []);
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        let bound = COMMANDS.iter().flat_map(|c| c.keybindings).count();
        assert_eq!(keymap.len().get() as usize, bound);
    }

    /// The list holds each chord of the table where it acts anywhere, then
    /// each key of a conversation where its region takes it (`MURMURE-540`).
    #[test]
    fn the_key_list_holds_every_chord_and_every_key_of_a_conversation() {
        let list = key_list(&Locale::En);
        let chords = COMMANDS.iter().flat_map(|c| c.keybindings).count();
        assert_eq!(list.len(), chords + REGION_KEYS.len());
        let palette = KeyRow {
            keys: KeyBinding::primary(KeyChar::K),
            action: "Command palette".to_owned(),
            place: KeyPlace::Anywhere,
        };
        assert_eq!(list[0], palette);
        let (anywhere, region) = list.split_at(chords);
        assert!(anywhere.iter().all(|row| row.place == KeyPlace::Anywhere));
        assert!(region.iter().all(|row| row.place != KeyPlace::Anywhere));
        let also = KeyRow {
            keys: KeyBinding::new(ModifierKeys::ALT, Key::Enter),
            action: "Also send the reply to the channel".to_owned(),
            place: KeyPlace::ThreadComposer,
        };
        assert!(region.contains(&also), "the chord of the box");
        assert_eq!(also.keys.to_string(), "Alt+Enter");
        assert!(ambre_commands::find(COMMANDS, KEYS).is_some());
    }

    /// The shell resolves its chords before a region sees a key. A key of a
    /// conversation that a chord held would never reach it (`MURMURE-541`).
    #[test]
    fn no_key_of_a_conversation_is_a_chord_of_the_table() {
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        for key in REGION_KEYS {
            assert_eq!(keymap.resolve(key.keys), None, "{}", key.keys);
        }
    }

    /// No chord of the table is one the browser services. Those are the
    /// clipboard chords, modern and legacy, and the undo and redo chords.
    /// Nor is it one the browser keeps from the page, such as the tab chords
    /// or the task manager of Chrome (`MURMURE-171`).
    #[test]
    fn no_chord_is_one_the_browser_services() {
        let reserved = [
            KeyBinding::shift(Key::Escape),
            KeyBinding::primary(KeyChar::W),
            KeyBinding::primary(KeyChar::T),
            KeyBinding::primary(KeyChar::N),
            KeyBinding::primary_shift(KeyChar::W),
            KeyBinding::primary_shift(KeyChar::T),
            KeyBinding::primary_shift(KeyChar::N),
            KeyBinding::new(ModifierKeys::PRIMARY, Key::Tab),
        ];
        let serviced: Vec<KeyBinding> = [
            shared::CUT_CHORDS,
            shared::COPY_CHORDS,
            shared::PASTE_CHORDS,
            shared::PASTE_PLAIN_CHORDS,
            shared::UNDO_CHORDS,
            shared::REDO_CHORDS,
            &reserved,
        ]
        .concat();
        for command in COMMANDS {
            for chord in command.keybindings {
                assert!(
                    !serviced.contains(chord),
                    "{} takes {chord}",
                    command.id.as_str()
                );
            }
        }
    }
}
