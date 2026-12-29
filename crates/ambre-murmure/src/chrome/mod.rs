//! Murmure-specific chrome, built on the app-agnostic `ambre-chrome` toolkit:
//! per-app chrome lives in the app crate, not the launcher
//! (`ambre-spec-architecture.md`). Wasm-only, like the rest of the chrome
//! stack (leptos CSR and DOM).

/// The channel list of the sidebar and the phone tabs.
mod channel_list;
/// The menu of a channel, and the page of a deleted one.
mod channel_menu;
/// The confirmations the page asks for.
mod dialogs;
/// The name of a direct message, and the line of one nobody else reads.
mod direct;
/// The handler of the shell's commands and keys.
mod handler;
/// The channel and thread headers, and the member list.
mod header;
/// The panel that lists the members of a channel.
mod member_list;
/// The page of a link the user cannot follow yet.
mod message_link;
/// The dialog that creates a channel, and the card of a new private one.
mod new_channel;
/// The panels that float over the canvas.
mod panels;
/// The pinned messages of the channel shown, and the notices of a pin.
mod pins;
/// The topic and the category of a channel.
mod placing;
/// The mute, the hide and the show of the channel shown.
mod quiet;
/// The details of a saved copy the relay threw away.
mod refused_copy;
/// The view state of the page, fed by the events of the Logic thread.
mod relay;
/// The bar of the main actions of a message.
mod row_bar;
/// The message search box and its results.
mod search;
/// The shell regions of the panes, and the toasts of the events.
mod shell;
/// The space switcher, the space screen and the controls of a space.
mod spaces;

pub use crate::ui::notices::{
    CHANNEL_NOT_CHANGED, CHANNEL_NOT_OPENED, DIRECT_MESSAGE_NOT_OPENED, ROOT_LOST, SPACE_NOT_OPENED,
};
pub use channel_list::{ChannelList, PhoneTabs};
pub use channel_menu::{ChannelMenu, ChannelMenuAt, GonePage};
pub use dialogs::{
    ChannelMentionConfirm, DeleteConfirm, LinkConfirm, LinkTarget, UnprovenThreadsConfirm,
};
pub use direct::{DirectAlone, DirectNameDialog};
pub use handler::MurmureHandler;
pub use header::{ChannelHeader, InviteControl, ThreadHeader};
pub use member_list::MemberList;
pub use message_link::LinkPage;
pub use new_channel::{ChannelReady, NewChannelDialog};
pub use panels::{EmojiPicker, KeyList, MarkBarPanel, MentionPanel, Shortcuts, notify_read};
pub use pins::{PinList, notify_pin};
pub use placing::{PlacingDialog, notify_placed};
pub use quiet::ChannelQuiet;
pub use refused_copy::RefusedCopyDialog;
pub use relay::{
    MurmureRelay, Notice, PageVisibility, SearchBox, SearchGroup, UnprovenThreads, coverage,
};
pub use row_bar::{MessageBar, pointing};
pub use search::MessageSearch;
use shell::focus_of;
pub use shell::{notify_event, panel_label, panel_open};
pub use spaces::{SpaceList, SpaceReady, SpaceScreen, head_name};
