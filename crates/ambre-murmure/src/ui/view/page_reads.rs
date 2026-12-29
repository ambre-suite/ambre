//! What the page hands a message region: its reads, and the acts the region
//! asks of it.
use super::state::{CapRoom, CappedDraft};
use crate::message::{Attachment, TextStyle};
use crate::ui::commands::{AskedAll, MessageTarget, PendingEdit};
use crate::ui::composer::{BarPress, DraftOf};
use crate::ui::drafts::DraftShelf;
use crate::ui::markers::MarkBar;
use crate::ui::mention_list::{MentionEntry, MentionList};
use crate::ui::message_link::LinkedRow;
use crate::ui::uploads::PickedFile;
use crate::{MurmurePane, Region};
use ambre_bus::{Authored, Instant};
use ambre_canvas::TextInput;
use ambre_core::PageLoad;
use ambre_core::id::{Channel, Id, User};
use ambre_core::index::Pos;
use ambre_core::{Px, View};
use std::rc::Rc;

/// What the page tells a region: the pane, a member's name, a time.
#[derive(Clone)]
pub struct PageReads {
    /// The pane the shell shows now.
    pub pane: Rc<dyn Fn() -> MurmurePane>,
    /// The name of a member, `None` when the page knows none.
    pub name_of: Rc<dyn Fn(Id<User>) -> Option<ambre_core::Validated<ambre_core::DisplayName>>>,
    /// A time, in the reader's language and zone (`MURMURE-418`).
    pub time_of: Rc<dyn Fn(Instant<Authored>) -> String>,
    /// The day of an instant in the reader's zone, which a day divider
    /// names (`MURMURE-749`).
    pub day_of: Rc<dyn Fn(Instant<Authored>) -> crate::ui::paint::Day>,
    /// The page's monotonic clock: the wheel and the pictures read it.
    pub now: Rc<dyn Fn() -> Instant<PageLoad>>,
    /// The user's wall clock: it dates a message, an edit, a reaction and a
    /// typing sample. The page's clock restarts at every load, so it never
    /// dates anything a peer reads.
    pub wall_clock: Rc<dyn Fn() -> Instant<Authored>>,
    /// The motion the user asks for: under reduced motion an animated
    /// picture holds its first frame (`MURMURE-130`).
    pub motion: Rc<dyn Fn() -> crate::ui::pictures::Motion>,
    /// Say a text to a screen reader, through the polite live region of the
    /// content (`CHROME-023`). It holds no element that takes the focus.
    pub announce: Rc<dyn Fn(&str)>,
    /// Hand the page the message a right-click or a long press fell on,
    /// `None` off any message. The page opens its actions; nothing is sent
    /// (`MURMURE-424`).
    pub act_on: Rc<dyn Fn(Option<MessageTarget>)>,
    /// Take the edit the member asked for from the actions of a message,
    /// which the channel's composer loads (`MURMURE-203`). Given `true`, it
    /// takes a reply alone, for the thread's composer (`MURMURE-526`).
    pub take_edit: Rc<dyn Fn(Region) -> Option<PendingEdit>>,
    /// Go to the pane before this one, as the back control of the header
    /// does: Escape in a thread's list closes it (`MURMURE-528`).
    pub back: Rc<dyn Fn()>,
    /// Go to a pane, as the reply action of a message does: a press on a
    /// reply count opens its thread (`MURMURE-941`).
    pub open: Rc<dyn Fn(MurmurePane)>,
    /// The signed-in member, whose last message the up arrow edits
    /// (`MURMURE-178`).
    pub me: Rc<dyn Fn() -> Option<Id<User>>>,
    /// The page's input pipe. A press in the composer gives it the keyboard
    /// focus, and its caret follows the composer's (`MURMURE-430`).
    pub pipe: TextInput,
    /// The members of a channel by name, as the Logic thread last listed
    /// them. The `@` list offers them (`MURMURE-551`).
    #[expect(
        clippy::type_complexity,
        reason = "each `Id<_>` names its kind, and no alias may hide it"
    )]
    pub members_of:
        Rc<dyn Fn(Id<Channel>) -> Vec<(Id<User>, ambre_core::Validated<ambre_core::DisplayName>)>>,
    /// Hand the page the `@` list to draw, or `None` to close it. The flag
    /// names the thread's region (`MURMURE-555`).
    pub show_mentions: Rc<dyn Fn(Region, Option<MentionList>)>,
    /// Take the entry a click picked in the `@` list. Given `true`, it takes
    /// a pick in the thread's list alone (`MURMURE-555`).
    pub take_pick: Rc<dyn Fn(Region) -> Option<Pos<MentionEntry>>>,
    /// Hand the page the format bar to draw over a selection, or `None` to
    /// close it. The flag names the thread's region (`MURMURE-432`).
    pub show_bar: Rc<dyn Fn(Region, Option<MarkBar>)>,
    /// Take the style a press on the format bar asked for. Given `true`, it
    /// takes a press on the thread's bar alone (`MURMURE-432`).
    pub take_press: Rc<dyn Fn(Region) -> Option<TextStyle>>,
    /// Take the send its author cancelled at the `@channel` question, which
    /// the composer gets back. Given `true`, it takes a reply alone
    /// (`MURMURE-558`).
    pub take_returned: Rc<dyn Fn(Region) -> Option<AskedAll>>,
    /// Take the draft the storage cap sent back, with its channel, which
    /// the channel's composer gets back (`MURMURE-862`).
    pub take_capped: Rc<dyn Fn() -> Option<CappedDraft>>,
    /// Hand the page where the banner of the cap ends, from the foot of the
    /// channel's region. Answers the channel whose draft the storage cap
    /// holds, framed as unsent until a send leaves it, and the room its
    /// banner takes (`MURMURE-863`).
    pub cap_line: Rc<dyn Fn(Px<View>) -> Option<CapRoom>>,
    /// A send left the channel's composer of that channel.
    pub cap_sent: Rc<dyn Fn(Id<Channel>)>,
    /// Open the address of a link a click landed on, in a fresh tab with no
    /// opener (`MURMURE-567`).
    pub open_link: Rc<dyn Fn(&ambre_core::LinkUrl)>,
    /// The row the region rests on for the link the page followed
    /// (`MURMURE-351`).
    pub linked: Rc<dyn Fn(Region) -> Option<LinkedRow>>,
    /// The user pressed the region: the page forgets the link it followed
    /// (`MURMURE-985`).
    pub leave_link: Rc<dyn Fn()>,
    /// Ask before a link opens whose text names another host than its
    /// target. The page opens it on the user's yes alone (`MURMURE-898`).
    pub check_link: Rc<dyn Fn(crate::ui::links::LinkCheck)>,
    /// Show the details of a saved copy thrown away (`MURMURE-1003`).
    pub show_refused: Rc<dyn Fn(crate::ui::list::RefusedCopy)>,
    /// Show the target of the link under the pointer, or under a long
    /// press; `None` hides it (`MURMURE-899`).
    #[expect(
        clippy::type_complexity,
        reason = "a borrowed target spares a clone on each move of the pointer"
    )]
    pub show_target: Rc<dyn Fn(Option<&ambre_core::LinkUrl>)>,
    /// Show the bar of a message of the region, or hide it.
    pub show_row_bar: Rc<dyn Fn(Region, Option<super::RowBar>)>,
    /// Whether the pointer is over the canvas of the region, or over the bar.
    pub pointing: Rc<dyn Fn(Region) -> super::Pointing>,
    /// The drafts the device keeps, which every region reads before a paint
    /// and writes after it (`MURMURE-210`).
    pub drafts: DraftShelf,
    /// Open the emoji picker on the composer of a region. The flag names
    /// the thread's region (`MURMURE-139`).
    pub ask_emoji: Rc<dyn Fn(Region)>,
    /// Take the emoji the picker picked for the composer. Given `true`, it
    /// takes a pick for the thread's composer alone (`MURMURE-139`).
    pub take_emoji: Rc<dyn Fn(Region) -> Option<ambre_bus::Emoji>>,
    /// Take the files the member dropped, pasted or picked in the region
    /// since the last frame, each with the draft it goes to. The composer of
    /// that region uploads them (`MURMURE-132`, `MURMURE-856`).
    pub take_files: Rc<dyn Fn(Region) -> Vec<(DraftOf, PickedFile)>>,
    /// Take what a press on a control of the composer asked of the region:
    /// a mention or a send (`MURMURE-792`, `MURMURE-793`).
    pub take_bar: Rc<dyn Fn(Region) -> Option<BarPress>>,
    /// The name of a channel, `None` when the page knows none. An empty
    /// composer names its channel (`MURMURE-787`).
    pub channel_name: Rc<dyn Fn(Id<Channel>) -> Option<ambre_core::Validated<ambre_core::Name>>>,
    /// Hand the page a file a click on its chip fetched: an image opens at
    /// full size, any other file is saved.
    pub save_file: SaveFile,
    /// Warn the user, in a toast: an upload failed (`MURMURE-133`).
    pub warn: Rc<dyn Fn(&str)>,
    /// What the video region shows of the call of the page, `None` out of a call. The channel
    /// region draws it above its composer (`MURMURE-620`, `MURMURE-651`).
    pub call: Rc<dyn Fn() -> Option<crate::ui::call_videos::CallStage>>,
    /// How far down a banner floating over the channel region covers it, zero while none does.
    /// The list starts under it (`MURMURE-872`).
    pub covered_top: Rc<dyn Fn() -> Px<View>>,
    /// The room the line of a direct message nobody else reads takes, in the
    /// place of the composer of the region. `None` while a message has a
    /// reader (`MURMURE-990`).
    pub shut: Rc<dyn Fn(Region) -> Option<Px<View>>>,
    /// Hand the page a press on the video region. An arrow turns the page of the grid, and the
    /// tile of a participant pins it (`MURMURE-654`, `MURMURE-668`).
    pub press_call: Rc<dyn Fn(crate::ui::call_videos::CallPress)>,
    /// Join the call of a call card whose `Join` a click or a tap pressed,
    /// in its channel, as the `Join call` action does (`MURMURE-746`).
    pub join_call: Rc<dyn Fn(Id<ambre_core::id::Call>, Id<Channel>)>,
}

/// What the page does with a file fetched, and its bytes.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
pub type SaveFile = Rc<dyn Fn(&Attachment, ambre_core::Payload<ambre_core::MediaBytes>)>;
