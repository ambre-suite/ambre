//! The view state of a Murmure page and the visibility of the page.

use super::search::SearchBox;
use crate::SpaceRanks;
use crate::message::LogicCommand;
use crate::message::{MemberView, SpaceCommand, TextStyle};
use crate::ui::commands::{AskedAll, MessageTarget, PendingDelete, PendingEdit, Picking};
use crate::ui::composer::DraftOf;
use crate::ui::drafts::DraftShelf;
use crate::ui::markers::MarkBar;
use crate::ui::mention_list::{MentionEntry, MentionList};
use crate::ui::uploads::PickedFile;
use crate::ui::view::RowBar;
use crate::{
    Folds, LiveCalls, MurmurePane, Narrowing, PhoneTab, Region, Sidebar, SidebarGroup, SpaceHead,
};
use ambre_bus::{Authored, Instant};
use ambre_core::id::{Channel, Document, Id, Space, User};
use ambre_core::index::Pos;
use ambre_core::{Name, Px, StepDirection, Validated, View};
use leptos::prelude::*;
use std::collections::{HashMap, HashSet};

/// Whether the browser shows the page, so the user can read the channel
/// the pane holds (`MURMURE-146`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageVisibility {
    Hidden,
    Visible,
}

impl PageVisibility {
    /// [`PageVisibility::Visible`] when `visible` holds.
    pub fn visible_if(visible: bool) -> Self {
        if visible {
            PageVisibility::Visible
        } else {
            PageVisibility::Hidden
        }
    }
}

/// The channel a removal left, with the threads it set apart for the
/// owner's word (`MURMURE-737`).
pub type UnprovenThreads = (Id<Channel>, Vec<Id<Document>>);

/// The view state of a Murmure page, fed by the events of the Logic thread
/// (`ARCH-018`). The launcher hands it every event, and sends the commands
/// it answers. It names no variant itself.
#[derive(Clone, Copy)]
pub struct MurmureRelay {
    /// What the sidebar is drawn from.
    pub sidebar: RwSignal<Sidebar>,
    /// The pane the user is in.
    pub pane: RwSignal<MurmurePane>,
    /// The channels this page asked the Logic thread to open.
    pub(super) opened: RwSignal<HashSet<Id<Channel>>>,
    /// The member list of each open space, as its last event drew it.
    pub(in crate::chrome) members: RwSignal<HashMap<Id<Space>, Vec<MemberView>>>,
    /// This user, once the session names them. The palette never offers a
    /// direct message with oneself.
    pub(in crate::chrome) me: RwSignal<Option<Id<User>>>,
    /// The search box of the command bar, closed until the find chord.
    pub search: RwSignal<SearchBox>,
    /// The member whose key was fetched for an invite, and the channel it
    /// goes into. The answer becomes that invite, not a direct message.
    pub(super) inviting: RwSignal<Option<(Id<User>, Id<Channel>)>>,
    /// The members of each open channel, as the Logic thread last listed
    /// them. The invite control offers none of them, the `@` list offers them
    /// all (`MURMURE-551`), and the panel says who reads (`MURMURE-975`).
    pub(in crate::chrome) channel_members:
        RwSignal<HashMap<Id<Channel>, Vec<ambre_bus::MemberInfo>>>,
    /// The panel that lists them.
    pub(in crate::chrome) members_panel: RwSignal<crate::ui::channel_members_form_state::State>,
    /// The `@` list a region of the page shows, `None` while none is open
    /// (`MURMURE-555`).
    pub mentions: RwSignal<Option<MentionList>>,
    /// The entry a click picked in the `@` list, until its region takes it.
    picked: RwSignal<Option<(Region, Pos<MentionEntry>)>>,
    /// The format bar a region of the page shows, `None` while nothing is
    /// selected (`MURMURE-432`).
    pub mark_bar: RwSignal<Option<MarkBar>>,
    /// The style a press on the format bar asked for, until its region takes
    /// it.
    pressed_mark: RwSignal<Option<(Region, TextStyle)>>,
    /// What a press on a control of a composer asked, until its region takes
    /// it (`MURMURE-792`, `MURMURE-793`).
    pressed_bar: RwSignal<Option<(Region, crate::ui::composer::BarPress)>>,
    /// The other members who watch each open channel, as the Logic thread
    /// last heard them (`MURMURE-126`). A channel nobody watches has no entry.
    pub(super) watching: RwSignal<HashMap<Id<Channel>, HashSet<Id<User>>>>,
    /// The message the actions are open on, as the view last found it under
    /// a right-click or a long press. `None` once the menu closes.
    pub target: RwSignal<Option<MessageTarget>>,
    /// The deletion the dialog asks the member to confirm (`MURMURE-512`).
    /// `None` once confirmed or cancelled.
    pub deleting: RwSignal<Option<PendingDelete>>,
    /// The message the member asked to edit, until the channel's region
    /// loads it into the composer (`MURMURE-203`).
    pub editing: RwSignal<Option<PendingEdit>>,
    /// The list of keys shows (`MURMURE-540`).
    pub keys: RwSignal<ambre_chrome::Openness>,
    /// The `@channel` the dialog asks the author about (`MURMURE-557`).
    /// `None` once sent or cancelled.
    pub asking_all: RwSignal<Option<AskedAll>>,
    /// The link the dialog asks about before it opens, its text naming
    /// another host (`MURMURE-898`). `None` once opened or cancelled.
    pub checking_link: RwSignal<Option<crate::ui::links::LinkCheck>>,
    /// The saved copy whose details the dialog shows (`MURMURE-1003`). `None`
    /// once closed.
    pub refused_copy: RwSignal<Option<crate::ui::list::RefusedCopy>>,
    /// The target of the link under the pointer or a long press, which the
    /// status line shows (`MURMURE-899`).
    pub link_target: RwSignal<Option<ambre_core::LinkUrl>>,
    /// The bar of the main actions of a message, `None` while none shows.
    pub row_bar: RwSignal<Option<RowBar>>,
    /// The send the author cancelled, until its region takes the draft back
    /// (`MURMURE-558`).
    pub(super) returned: RwSignal<Option<AskedAll>>,
    /// The channel whose send the storage cap refused, with the document
    /// the relay refused, until a send leaves that channel again
    /// (`MURMURE-863`). The banner and Retry read it.
    pub capped: RwSignal<Option<(Id<Channel>, Id<Document>)>>,
    /// The draft that send held, until the channel's region takes it back
    /// (`MURMURE-862`).
    pub(super) capped_draft: RwSignal<Option<(Id<Channel>, crate::message::HeldSend)>>,
    /// Where the banner of the cap ends, from the foot of the channel's
    /// canvas, as the view last painted the composer (`MURMURE-863`).
    pub cap_band: RwSignal<Px<View>>,
    /// The threads a removal from a channel set apart, which the dialog asks
    /// the owner to erase or keep (`MURMURE-737`). `None` once answered.
    pub unproven: RwSignal<Option<UnprovenThreads>>,
    /// The drafts the device keeps. A lost channel takes its own, and a
    /// sign-out takes them all (`MURMURE-215`, `MURMURE-216`).
    drafts: StoredValue<DraftShelf, LocalStorage>,
    /// What the emoji picker is open for, `None` while it is closed.
    pub picking: RwSignal<Option<Picking>>,
    /// The emoji the picker picked for a composer, until its region takes
    /// it (`MURMURE-139`).
    picked_emoji: RwSignal<Option<(Region, ambre_bus::Emoji)>>,
    /// The files dropped, pasted or picked by an attach, each for the draft it
    /// goes to. Each waits until the region of that draft takes it to upload
    /// (`MURMURE-132`, `MURMURE-856`).
    dropped_files: RwSignal<Vec<(DraftOf, PickedFile)>>,
    /// The groups of the sidebar the user folded (`MURMURE-720`).
    pub folds: RwSignal<Folds>,
    /// The live calls the page knows, by channel, which the sidebar marks (`MURMURE-689`).
    pub calls: RwSignal<LiveCalls>,
    /// The link the user opened, until the page shows its message or the user
    /// goes elsewhere (`MURMURE-351`).
    pub arriving: RwSignal<Option<crate::ui::message_link::MessageLink>>,
    /// The link the page followed, until the next press (`MURMURE-985`).
    pub(super) linked: RwSignal<Option<crate::ui::message_link::Linked>>,
    /// The space the user chose in the switcher, `None` for the first (`MURMURE-712`).
    pub space: RwSignal<Option<Id<Space>>>,
    /// The tab of the bar of the phone (`MURMURE-717`).
    pub tab: RwSignal<PhoneTab>,
    /// The view of the `Unread` shortcut: every channel, or the unread ones (`MURMURE-820`).
    pub narrowing: RwSignal<Narrowing>,
    /// When the open call message of each channel was written, which the line under the entry
    /// of the channel shown counts from (`MURMURE-763`).
    pub call_starts: RwSignal<HashMap<Id<Channel>, Instant<Authored>>>,
    /// The screen that creates or joins a space shows (`MURMURE-756`).
    pub space_screen: RwSignal<ambre_chrome::Openness>,
    /// The space whose people the dialog of the shell shows (`SYNC-409`).
    /// The shell clears it once the dialog closed.
    pub people: RwSignal<Option<Id<ambre_core::id::Space>>>,
    /// What the user asked to leave or to delete, until the shell takes it
    /// (`SYNC-418`).
    pub parting: RwSignal<Option<crate::ui::channel_menu::Parting>>,
    /// The pins of each channel (`MURMURE-339`).
    pub(in crate::chrome) pins: RwSignal<crate::ui::pins::PinBoard>,
    /// The menu of a channel, `None` while none is open (`MURMURE-979`).
    pub(in crate::chrome) channel_menu: RwSignal<Option<crate::chrome::ChannelMenuAt>>,
    /// The channel whose hide waits for its confirmation (`MURMURE-282`).
    pub(in crate::chrome) hiding: RwSignal<Option<Id<Channel>>>,
    /// What another owner put in the trash under the eyes of the user
    /// (`MURMURE-981`).
    pub(in crate::chrome) gone: RwSignal<Option<crate::ui::channel_menu::Gone>>,
    /// What that screen holds while it is open (`MURMURE-764`).
    pub space_draft: RwSignal<crate::ui::space_screen::SpaceDraft>,
    /// The dialog that creates a channel (`MURMURE-969`).
    pub(in crate::chrome) new_channel: RwSignal<crate::ui::channel_form_state::State>,
    /// The dialog that names a direct message (`MURMURE-992`).
    pub(in crate::chrome) direct_name: RwSignal<crate::ui::direct_name_form_state::State>,
    /// The dialog of the topic and the category of a channel (`MURMURE-995`).
    pub(in crate::chrome) placing: RwSignal<crate::ui::placing_form_state::State>,
    /// The channel this page just gave a category, until it shows there.
    pub(in crate::chrome) moving: RwSignal<Option<(Id<Channel>, Id<ambre_core::id::Category>)>>,
    /// The private channel this page just created, while its creator is alone in
    /// it and nobody wrote (`MURMURE-971`).
    pub(in crate::chrome) fresh: RwSignal<Option<Id<Channel>>>,
    /// The list of the members to invite into the channel shown is open.
    pub(in crate::chrome) invite_open: RwSignal<ambre_chrome::Openness>,
    /// A join the page followed, until a new space opens or none does (`MURMURE-772`).
    pub(in crate::chrome) pending_join: RwSignal<Option<crate::ui::space_screen::PendingJoin>>,
}

impl Default for MurmureRelay {
    fn default() -> Self {
        Self::new()
    }
}

impl MurmureRelay {
    /// An empty sidebar on the channel list.
    pub fn new() -> Self {
        Self {
            sidebar: RwSignal::new(Sidebar::default()),
            pane: RwSignal::new(MurmurePane::default()),
            opened: RwSignal::new(HashSet::new()),
            members: RwSignal::new(HashMap::new()),
            me: RwSignal::new(None),
            search: RwSignal::new(SearchBox::default()),
            inviting: RwSignal::new(None),
            channel_members: RwSignal::new(HashMap::new()),
            members_panel: RwSignal::new(crate::ui::channel_members_form_state::State::default()),
            mentions: RwSignal::new(None),
            picked: RwSignal::new(None),
            mark_bar: RwSignal::new(None),
            pressed_mark: RwSignal::new(None),
            pressed_bar: RwSignal::new(None),
            watching: RwSignal::new(HashMap::new()),
            target: RwSignal::new(None),
            deleting: RwSignal::new(None),
            editing: RwSignal::new(None),
            asking_all: RwSignal::new(None),
            checking_link: RwSignal::new(None),
            refused_copy: RwSignal::new(None),
            link_target: RwSignal::new(None),
            row_bar: RwSignal::new(None),
            returned: RwSignal::new(None),
            capped: RwSignal::new(None),
            capped_draft: RwSignal::new(None),
            cap_band: RwSignal::new(Px::<View>::ZERO),
            unproven: RwSignal::new(None),
            keys: RwSignal::new(ambre_chrome::Openness::Closed),
            drafts: StoredValue::new_local(DraftShelf::default()),
            picking: RwSignal::new(None),
            picked_emoji: RwSignal::new(None),
            dropped_files: RwSignal::new(Vec::new()),
            folds: RwSignal::new(Folds::default()),
            calls: RwSignal::new(LiveCalls::default()),
            arriving: RwSignal::new(None),
            linked: RwSignal::new(None),
            space: RwSignal::new(None),
            tab: RwSignal::new(PhoneTab::Channels),
            narrowing: RwSignal::new(Narrowing::Whole),
            call_starts: RwSignal::new(HashMap::new()),
            space_screen: RwSignal::new(ambre_chrome::Openness::Closed),
            people: RwSignal::new(None),
            parting: RwSignal::new(None),
            pins: RwSignal::new(crate::ui::pins::PinBoard::default()),
            channel_menu: RwSignal::new(None),
            hiding: RwSignal::new(None),
            gone: RwSignal::new(None),
            direct_name: RwSignal::default(),
            placing: RwSignal::default(),
            moving: RwSignal::new(None),
            space_draft: RwSignal::new(crate::ui::space_screen::SpaceDraft::default()),
            new_channel: RwSignal::new(crate::ui::channel_form_state::State::default()),
            fresh: RwSignal::new(None),
            invite_open: RwSignal::new(ambre_chrome::Openness::Closed),
            pending_join: RwSignal::new(None),
        }
    }

    /// The space the sidebar shows: the one the user chose, else the first (`MURMURE-711`).
    pub fn shown_space(&self) -> Signal<Option<Id<Space>>> {
        let (sidebar, space) = (self.sidebar, self.space);
        Signal::derive(move || sidebar.with(|s| s.shown_space(space.get())))
    }

    /// Shows the space of `rank`, counted from zero in the order of the switcher. Nothing opens,
    /// nothing is joined and no cursor moves (`MURMURE-712`, `MURMURE-713`).
    pub fn show_space(&self, rank: Pos<SpaceRanks>) {
        if let Some(space) = self
            .sidebar
            .with_untracked(|s| s.spaces().get(rank.to_usize()).copied())
        {
            self.space.set(Some(space));
        }
    }

    /// Folds the group `group`, or unfolds it. Nothing leaves the page (`MURMURE-720`,
    /// `MURMURE-724`).
    pub fn toggle_fold(&self, group: SidebarGroup) {
        self.folds.update(|f| f.toggle(group));
    }

    /// Shows the view of `tab` in place of the channel list of a phone. The search tab opens the
    /// search box (`MURMURE-717`).
    pub fn choose_tab(&self, tab: PhoneTab) {
        self.tab.set(tab);
        if tab == PhoneTab::Search {
            self.search
                .update(|s| s.open = ambre_chrome::Openness::Open);
        }
    }

    /// The draft the composer of `region` shows now, which a file handed to
    /// it joins (`MURMURE-928`).
    pub fn draft_of(&self, region: Region) -> Option<DraftOf> {
        match (region, self.pane.get_untracked()) {
            (Region::Channel, pane) => pane.shown_channel().map(DraftOf::Channel),
            (Region::Thread, MurmurePane::Thread { channel, root }) => {
                Some(DraftOf::Thread(channel, root.message))
            }
            (Region::Thread, _) => None,
        }
    }

    /// The page read `file`, dropped, pasted or picked for the draft `of`.
    pub fn drop_file(&self, of: DraftOf, file: PickedFile) {
        self.dropped_files.update(|files| files.push((of, file)));
    }

    /// The files handed to `region` since the last call, taken once. The
    /// files of the other region wait for it (`MURMURE-856`).
    pub fn take_files(&self, region: Region) -> Vec<(DraftOf, PickedFile)> {
        self.dropped_files
            .try_update_untracked(|files| {
                let (taken, kept) = std::mem::take(files)
                    .into_iter()
                    .partition(|(of, _)| of.region() == region);
                *files = kept;
                taken
            })
            .unwrap_or_default()
    }

    /// A press on mention or send in the composer of `region`, which the
    /// region takes on its next frame (`MURMURE-792`, `MURMURE-793`).
    pub fn press_bar(&self, region: Region, press: crate::ui::composer::BarPress) {
        self.pressed_bar.set(Some((region, press)));
    }

    /// The press on a control of the composer of `region`, taken once.
    pub fn take_bar(&self, region: Region) -> Option<crate::ui::composer::BarPress> {
        let (pressed, press) = self.pressed_bar.get_untracked()?;
        if pressed != region {
            return None;
        }
        self.pressed_bar.set(None);
        Some(press)
    }

    /// How a sentence names `channel`, read once: the composer names its
    /// channel while empty (`MURMURE-787`).
    pub fn called(&self, channel: Id<Channel>) -> Option<String> {
        self.sidebar.with_untracked(|s| s.called(channel))
    }

    /// The name the sidebar shows for `channel`, read once.
    pub fn name_of(&self, channel: Id<Channel>) -> Option<Validated<Name>> {
        self.sidebar.with_untracked(|s| s.name_of(channel))
    }

    /// Open the emoji picker on the composer of `region` (`MURMURE-139`).
    pub fn ask_emoji(&self, region: Region) {
        self.picking.set(Some(Picking::Composer { region }));
    }

    /// The member picked `emoji`, stamped `now`, and the picker closes. A
    /// pick for a composer waits for its region, and a pick for a message
    /// is the reaction to send (`MURMURE-139`, `MURMURE-140`). `None` with
    /// the picker closed, or for a composer.
    pub fn pick_emoji(
        &self,
        emoji: ambre_bus::Emoji,
        now: Instant<Authored>,
    ) -> Option<LogicCommand> {
        let picking = self.picking.get_untracked()?;
        self.picking.set(None);
        match picking {
            Picking::Composer { region } => {
                self.picked_emoji.set(Some((region, emoji)));
                None
            }
            Picking::Reaction(pending) => Some(pending.command(emoji, now)),
        }
    }

    /// The emoji picked for the composer of `region`, taken once.
    pub fn take_emoji(&self, region: Region) -> Option<ambre_bus::Emoji> {
        let (picked, emoji) = self.picked_emoji.get_untracked()?;
        if picked != region {
            return None;
        }
        self.picked_emoji.set(None);
        Some(emoji)
    }

    /// The drafts the device keeps, which every region of the page shares.
    pub fn drafts(&self) -> DraftShelf {
        self.drafts.get_value()
    }

    /// Delete the drafts of `channels`, which the user lost (`MURMURE-215`).
    pub(super) fn forget_drafts(&self, channels: &[Id<Channel>]) {
        let shelf = self.drafts();
        for channel in channels {
            shelf.forget_channel(*channel);
        }
    }

    /// The signed-in member, `None` before the session names them.
    pub fn me(&self) -> Option<Id<User>> {
        self.me.get_untracked()
    }

    /// What a Murmure page asks once its session is ready: the channels of
    /// its user and their activity. Neither opens a channel.
    pub fn boot() -> [LogicCommand; 2] {
        [
            LogicCommand::ListMemberChannels,
            LogicCommand::FetchActivity,
        ]
    }

    /// The name of the channel the pane shows, once known.
    pub fn channel_name(&self) -> Signal<Option<Validated<Name>>> {
        let (sidebar, pane) = (self.sidebar, self.pane);
        Signal::derive(move || {
            let channel = pane.get().shown_channel()?;
            sidebar.with(|s| s.name_of(channel))
        })
    }

    /// The topic of the channel the pane shows, if any
    /// (`MURMURE-778`).
    pub fn channel_topic(&self) -> Signal<Option<Validated<ambre_bus::ChannelTopic>>> {
        let (sidebar, pane) = (self.sidebar, self.pane);
        Signal::derive(move || {
            let channel = pane.get().shown_channel()?;
            sidebar.with(|s| s.topic_of(channel))
        })
    }

    /// Whether the channel the pane shows is a channel of a space, which the
    /// header names after a `#`. A direct message is named by its members.
    pub fn shows_space_channel(&self) -> Signal<bool> {
        let (sidebar, pane) = (self.sidebar, self.pane);
        Signal::derive(move || {
            pane.get()
                .shown_channel()
                .is_some_and(|channel| sidebar.with(|s| !s.is_direct(channel)))
        })
    }

    /// Select a channel of the sidebar. A joined one shows in the content,
    /// opened the first time only. One to join is joined first. Nothing is
    /// sent for the channel left behind (`MURMURE-167`).
    pub fn select(&self, channel: Id<Channel>) -> Option<LogicCommand> {
        let to_join = self
            .sidebar
            .with_untracked(|s| (!s.is_member(channel)).then(|| s.listed_in(channel)));
        match to_join {
            Some(space) => space.map(|space_id| LogicCommand::Space {
                space_id,
                command: SpaceCommand::JoinChannel {
                    channel_id: channel,
                },
            }),
            None => self.show(channel),
        }
    }

    /// Show the `@` list a region handed over, or close it. A region closes
    /// only its own list, so the other region's stays (`MURMURE-555`).
    pub fn show_mentions(&self, region: Region, list: Option<MentionList>) {
        let theirs = self
            .mentions
            .with_untracked(|shown| shown.as_ref().is_some_and(|s| s.region != region));
        if list.is_some() || !theirs {
            self.mentions.set(list);
        }
    }

    /// A click on the entry `index` of the `@` list shown: its region takes
    /// the pick at its next frame (`MURMURE-555`).
    pub fn pick_mention(&self, index: Pos<MentionEntry>) {
        if let Some(region) = self
            .mentions
            .with_untracked(|m| m.as_ref().map(|m| m.region))
        {
            self.picked.set(Some((region, index)));
        }
    }

    /// The pick of `region`, taken once.
    pub fn take_pick(&self, region: Region) -> Option<Pos<MentionEntry>> {
        let (picked, index) = self.picked.get_untracked()?;
        if picked != region {
            return None;
        }
        self.picked.set(None);
        Some(index)
    }

    /// Show the format bar a region handed over, or close it. A region
    /// closes only its own bar (`MURMURE-432`).
    pub fn show_bar(&self, region: Region, bar: Option<MarkBar>) {
        let theirs = self
            .mark_bar
            .with_untracked(|shown| shown.as_ref().is_some_and(|s| s.region != region));
        if bar.is_some() || !theirs {
            self.mark_bar.set(bar);
        }
    }

    /// Show the bar of a message `region` handed over, or hide it. A region
    /// hides only its own bar.
    pub fn show_row_bar(&self, region: Region, bar: Option<RowBar>) {
        let theirs = self
            .row_bar
            .with_untracked(|shown| shown.as_ref().is_some_and(|s| s.region != region));
        if bar.is_some() || !theirs {
            self.row_bar.set(bar);
        }
    }

    /// A press on the control of `style` in the format bar shown: its region
    /// takes it at its next frame (`MURMURE-432`).
    pub fn press_mark(&self, style: TextStyle) {
        if let Some(region) = self
            .mark_bar
            .with_untracked(|bar| bar.as_ref().map(|bar| bar.region))
        {
            self.pressed_mark.set(Some((region, style)));
        }
    }

    /// The press on the bar of `region`, taken once.
    pub fn take_press(&self, region: Region) -> Option<TextStyle> {
        let (pressed, style) = self.pressed_mark.get_untracked()?;
        if pressed != region {
            return None;
        }
        self.pressed_mark.set(None);
        Some(style)
    }

    /// The spaces of the sidebar, each with the role of the user once known
    /// (`MURMURE-583`).
    pub fn space_heads(&self) -> Memo<Vec<SpaceHead>> {
        let sidebar = self.sidebar;
        Memo::new(move |_| sidebar.with(Sidebar::space_heads))
    }

    /// Open the next channel with activity after the shown one, or the
    /// previous one (`MURMURE-176`). It sends no read cursor: the channel
    /// opens as a click opens it (`MURMURE-177`).
    pub fn jump(&self, direction: StepDirection) -> Option<LogicCommand> {
        let from = self.pane.get_untracked().shown_channel();
        let to = self
            .sidebar
            .with_untracked(|s| s.next_with_activity(from, direction))?;
        self.select(to)
    }

    pub(super) fn show(&self, channel: Id<Channel>) -> Option<LogicCommand> {
        self.pane.set(MurmurePane::channel(channel));
        let fresh = self
            .opened
            .try_update(|o| o.insert(channel))
            .unwrap_or(false);
        fresh.then_some(LogicCommand::OpenChannel {
            channel_id: channel,
        })
    }
}
