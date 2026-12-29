// ambre-app/src/shell/app_root/mod.rs
// The single root view (AppRoot): persistent chrome + canvas, landing overlay
// on `/`. Reads its wiring from context; the document binding is driven outside
// this tree by the per-frame route poll in `main`.

use super::super::*;
use super::call_bar::{CallBar, CallFloat, FollowBanner, RingAlert};
use super::header::HomedRows;
use super::share::{InviteLink, MurmureInviteLink};
use super::sync_badge::{SyncBadge, SyncShown};
use ambre_bus::DocType;
use ambre_bus::{Authored, Instant};
use ambre_chrome::Show;
use ambre_core::{Commands, StaticKey};
use ambre_murmure::MurmurePane;
use ambre_murmure::chrome::{
    ChannelHeader, ChannelList, ChannelMentionConfirm, ChannelMenu, ChannelQuiet, ChannelReady,
    DeleteConfirm, DirectAlone, DirectNameDialog, EmojiPicker, GonePage, InviteControl, KeyList,
    LinkConfirm, LinkPage, LinkTarget, MarkBarPanel, MemberList, MentionPanel, MessageBar,
    MessageSearch, MurmureRelay, NewChannelDialog, PhoneTabs, PinList, PlacingDialog, SpaceList,
    SpaceReady, SpaceScreen, ThreadHeader, UnprovenThreadsConfirm,
};
pub(crate) use gone::refused_head;
pub(crate) use shell_header::{AccountMenu, AccountWiring};
use shell_reach::{sign_out, toggle_theme};
pub(crate) use tables::{file_menu, page_access, palette_command, palette_icon, palette_table};

/// The cards that take the place of a document that is gone, or not read.
mod gone;
/// The shell of a Murmure page.
mod murmure_shell;
/// The phone surfaces of a document page: the insert button, the pinch chip, the sheets.
mod phone;
/// The root view of the shell and its clipboard commands.
mod root;
/// The header of a document: its title, its peers, its properties and its rows.
mod shell_header;
/// What the rows of the shell in the palette act on.
mod shell_reach;
/// The tables each document kind hands the palette, the menus and the creation bar.
mod tables;

#[cfg(test)]
pub(crate) use murmure_shell::MurmureShell;
#[cfg(test)]
pub(crate) use phone::{PhoneSurfaces, phone_surfaces};
pub(crate) use root::AppRoot;
pub(super) use root::{exec_clipboard, read_clipboard};
#[cfg(test)]
pub(crate) use tables::creation_bar;
