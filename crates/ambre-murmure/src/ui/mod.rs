//! The UI-thread half of Murmure: the canvas views of the message regions,
//! their painters, and the host-side models the chrome reads
//! (`UI-THREAD-062`).
//!
//! No module here holds an engine state or a document. A view rebuilds what it
//! draws from the events of [`crate::message`], and sends a command back.

/// The mute, camera, share and hang-up controls of a call.
pub mod call_controls;
/// The choice of microphone and speaker for a call.
pub mod call_devices;
/// The bubble and the pill a call shows away from its channel.
pub mod call_float;
/// The ring a call in a direct message plays, and its answer.
pub mod call_ring;
/// The tiles of the video region of a call.
pub mod call_videos;
/// The volume of each member of a call.
pub mod call_volumes;
/// The form state of the dialog that creates a channel.
pub mod channel_form_state;
/// The state of the panel that lists who reads a channel.
pub mod channel_members_form_state;
/// The rows of the menu of a channel, and what a departure asks.
pub mod channel_menu;
/// The commands and keys Murmure registers with the shell.
pub mod commands;
/// The band where a member writes, edits and sends a message.
pub mod composer;
/// The form state of the dialog that names a direct message.
pub mod direct_name_form_state;
/// The unsent drafts the device keeps per channel.
pub mod drafts;
/// The emoji the picker offers and their search.
pub mod emoji;
/// The form state of the emoji picker.
pub mod emoji_form_state;
/// The faces of the avatars the canvases draw.
pub mod faces;
/// The pane the user is in and the region each view takes.
pub(crate) mod layout;
/// The host a link opens, and the check of a text that names another.
pub mod links;
/// The messages a region lists and the words of each row.
pub mod list;
/// The ink and weight each body style takes.
pub(crate) mod look;
/// The style marks a draft carries and the bar that sets them.
pub mod markers;
/// The members and channels the `@` list offers.
pub mod mention_list;
/// The address of a message, and the link it reads back as.
pub mod message_link;
/// The words a failed step shows the user.
pub mod notices;
/// The drawing of the message list on a surface.
pub mod paint;
/// The images a view decodes and plays.
pub mod pictures;
/// What the page knows of the pins of each channel.
pub mod pins;
/// The form state of the topic and the category of a channel.
pub mod placing_form_state;
/// The words a screen reader hears from the composer.
pub(crate) mod read_aloud;
/// The text a drag selects across messages.
pub mod select;
/// The channels, sections and spaces the sidebar lists.
pub(crate) mod sidebar;
/// The model of the screen that creates or joins a space.
pub mod space_screen;
/// A conversation the browser tests of a host feed a view.
#[cfg(feature = "testing")]
pub mod testing;
/// The files a draft carries while they upload.
pub mod uploads;
/// The canvas view of a message region.
pub mod view;
