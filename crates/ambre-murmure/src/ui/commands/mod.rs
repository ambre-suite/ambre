//! Murmure's command registry: one `Command` per shortcut the shell routes
//! (the Murmure keyboard spec, `UI-THREAD-019`).
//!
//! A key inside a conversation, such as the up arrow of an empty composer, is
//! the message region's. The region holds the focus it needs. The find chord opens the search of Murmure, as it opens the find of the
//! other applications.
//!
//! The actions of a message are commands of the same table, with no chord
//! (`MURMURE-419`). The menu of a message offers the ones its target allows.

pub use call::{
    ACCEPT, ACCEPT_COMMAND, BACK_TO_CALL, BACK_TO_CALL_COMMAND, CAMERA_OFF, CAMERA_OFF_COMMAND,
    CAMERA_ON, CAMERA_ON_COMMAND, DECLINE, DECLINE_COMMAND, DEVICES, DEVICES_COMMAND, FILL,
    FILL_COMMAND, HANG_UP, HANG_UP_COMMAND, MUTE, MUTE_COMMAND, NEXT_PAGE, NEXT_PAGE_COMMAND,
    PARTICIPANTS, PARTICIPANTS_COMMAND, PIN, PIN_COMMAND, PREVIOUS_PAGE, PREVIOUS_PAGE_COMMAND,
    SHARE_SCREEN, SHARE_SCREEN_COMMAND, SHRINK, SHRINK_COMMAND, START_CALL, START_CALL_COMMAND,
    STOP_SHARING, STOP_SHARING_COMMAND, UNMUTE, UNMUTE_COMMAND, UNPIN, UNPIN_COMMAND, call_command,
    call_verb, pin_command,
};
pub use message::{
    AskedAll, FromThread, MessageAction, MessageTarget, PendingDelete, PendingEdit,
    PendingReaction, Picking, Writer, asked_all_title, bar_actions, message_action,
    message_actions,
};

/// The commands of a call, their titles and their verbs.
mod call;
/// The actions of a message, the menu and what each leaves pending.
mod message;
/// Why a command cannot run now.
mod off;
/// The command registry of Murmure: the categories and the commands.
mod registry;

pub use off::{Aimed, Callee, Rings, Standing};
pub use registry::{
    COMMANDS, COPY_LINK, COPY_TEXT, DELETE, EDIT, EMOJI_KEY, JOIN_CALL, KEYS, KeyPlace, KeyRow,
    MARK_ALL_READ, MARK_UNREAD, NEXT_ACTIVITY, PALETTE, PIN_MESSAGE, PREVIOUS_ACTIVITY, REACT,
    REGION_KEYS, REPLY, RegionKey, SEARCH, SHOW_SPACE, SPACE_MODIFIERS, UNPIN_MESSAGE, UNTAGGED,
    bind_keys, chord_of, key_list,
};
#[cfg(target_arch = "wasm32")]
pub(crate) use registry::{DELETE_TITLE, KEYS_TITLE, SEARCH_TITLE};
