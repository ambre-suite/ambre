//! Murmure as its page mounts it, for the walk over its controls.
//!
//! The page holds the real shell, the real message list and its input pipe. No
//! relay stands behind them: the test plays the Logic thread. It hands the page
//! a space, its channels and their messages, and answers the open of a channel.
//! Every other command is recorded and answers nothing.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ambre_bus::Embed;
use ambre_bus::conduit::{self, Receiver, Sender};
use ambre_bus::{
    Authored, ChannelActivity, ChannelPlace, Consent, MemberChannel, MemberInfo, MemberStanding,
    RestEvent, Role,
};
use ambre_canvas::TextInput;
use ambre_chrome::commands::{Keymap, ModifierKeys};
use ambre_core::id::{Category, Channel, Document, Id, Message, Segment, Space, User};
use ambre_core::{
    CanvasCss, Count, DisplayName, Flags, Instant, Name, PageLoad, Px, Size, Validated,
};
use ambre_draw::testing::DrawOp;
use ambre_logic::app::{LogicCommand, UiEvent};
use ambre_murmure::chrome::MurmureRelay;
use ambre_murmure::message::{
    CatalogueEntry, CategoryView, Deletion, MemberView, MessageView, MurmureCommand, MurmureEvent,
    Pin, PinShown, PinView, Presence, Revision, SpaceCommand, SpaceEvent, ThreadHead,
};
use ambre_murmure::ui::view::{MurmureView, WindowWidth};
use ambre_murmure::{MessageRef, MurmurePane};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::page::{
    Listeners, Shown, clear_body, document, el, mount, pipe, send_key, set_address, slots,
    toile_signals,
};
use super::walk::Width;
use crate::host::{AppView, FrameHost};

/// What each channel says, the oldest first. The messages of Ada, the user of
/// the page, stand between those of Bruno.
const SAID: [(Who, &str); 4] = [
    (Who::Bruno, "The boat leaves at nine"),
    (Who::Ada, "I bring the charts"),
    (Who::Bruno, "And the coffee"),
    (Who::Ada, "Both"),
];

/// An author of [`SAID`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum Who {
    Ada,
    Bruno,
}

/// The channels the page lists.
#[derive(Clone, Copy)]
pub(super) struct Channels {
    pub(super) general: Id<Channel>,
    pub(super) sales: Id<Channel>,
    random: Id<Channel>,
    board: Id<Channel>,
    pub(super) direct: Id<Channel>,
}

/// A Murmure page and everything around it.
pub(super) struct Page {
    host: Rc<RefCell<FrameHost>>,
    outbox: crate::outbox::ShellOutbox,
    to_logic: Receiver<LogicCommand>,
    to_view: Sender<UiEvent>,
    mirror: crate::murmure_mirror::MurmureMirror,
    pub(super) relay: MurmureRelay,
    fonts: ambre_draw::FontContext,
    cache: ambre_canvas::TextCache,
    width: Width,
    /// The region of the thread, while one is open. The host binds it to a
    /// canvas of its own; the page of the test paints it beside the channel.
    thread: Option<MurmureView>,
    address: String,
    /// Dropped with the page.
    _listeners: Listeners,
    ada: Id<User>,
    bruno: Id<User>,
    space: Id<Space>,
    segment: Id<Segment>,
    pub(super) channels: Channels,
    messages: HashMap<Id<Channel>, Vec<MessageView>>,
    /// The commands the page sent, in order.
    pub(super) sent: Vec<LogicCommand>,
    drawn: String,
    /// The time of the next frame, in milliseconds. A frame moves it, so a rest
    /// ends in a set count of frames.
    clock: f64,
}

/// Forget the call of a page before this one: the thread holds it, not the page.
fn no_call() {
    use ambre_chrome::Openness;
    use ambre_murmure::ui::{call_controls, call_ring, call_videos};
    crate::call::phase().set(call_controls::CallPhase::Idle);
    crate::call::camera().set(call_controls::Camera::Off);
    crate::call::share().set(call_controls::Share::Off);
    crate::call::where_from().set(None);
    crate::call_ring::ring().set(call_ring::Ring::Quiet);
    crate::call_ring::clear_notice();
    crate::call_stage::fill().set(call_videos::Fill::Band);
    crate::call_stage::roster().set(Openness::Closed);
    crate::call_stage::devices().set(Openness::Closed);
}

impl Drop for Page {
    fn drop(&mut self) {
        // The region of the thread closes its lists on the relay of the page.
        self.thread = None;
        no_call();
        clear_body();
        set_address(&self.address);
    }
}

fn name(text: &str) -> Validated<Name> {
    Validated::parse(text).unwrap()
}

fn person(text: &str) -> Validated<DisplayName> {
    Validated::parse(text).unwrap()
}

fn message(author: Id<User>, at: u64, text: &str) -> MessageView {
    MessageView {
        id: Id::<Message>::mint(),
        author,
        ts: Instant::<Authored>::new(1_790_000_000_000 + at * 60_000),
        text: text.to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
        attachments: Vec::new(),
        reactions: Vec::new(),
        notice: None,
        edited: Revision::Original,
        deleted: Deletion::Live,
        thread: None,
        also_in_thread: None,
        call: None,
    }
}

impl Page {
    /// The page of a space whose user holds `role`, on its channel `general`.
    pub(super) async fn open(role: Role, width: Width) -> Self {
        let path = ambre_core::StaticKey::new("/fonts/NotoSans-Regular.ttf");
        let bytes = ambre_canvas::host::fetch_bytes(path).await.unwrap();
        let fonts =
            ambre_canvas::fonts::font_context_from_bytes(vec![ambre_core::Payload::new(bytes)]);
        clear_body();
        no_call();
        let listeners = Listeners::record();
        let address = super::page::address();
        set_address("/murmure");
        let (ui_tx, to_logic) = conduit::local::<LogicCommand>(slots());
        let outbox = crate::outbox::ShellOutbox::new(ui_tx);
        let (to_view, view_rx) = conduit::local::<UiEvent>(slots());
        let (paste_tx, paste_rx) = conduit::local(slots());
        let theme = ambre_canvas::ThemeControl::default();
        let cover = RwSignal::new(Default::default());
        let shell = mount(
            Shown {
                id: Id::<Document>::mint(),
                booted: ambre_bus::DocType::Murmure,
                sheets: RwSignal::new(Vec::new()),
                trame: super::page::trame_signals(cover),
                prose: crate::host::ProseSignals::new(),
                toile: toile_signals(cover),
                figures: RwSignal::new(None),
                zoom: RwSignal::new(ambre_core::Scale::ONE),
            },
            &outbox,
            paste_tx,
            &theme,
        );
        let pipe: TextInput = pipe();
        let (relay, mirror) = shell.murmure(&outbox);
        let view = MurmureView::new(
            Some(ambre_bus::Feed::embedded(view_rx)),
            Some(outbox.port()),
            ambre_canvas::BusyPublisher::new(),
            crate::host::page_reads(relay, pipe.clone(), Rc::new(|_| {})),
            Size::new(Px::new(800), Px::new(600)),
            theme,
        );
        let host = Rc::new(RefCell::new(FrameHost::new(
            AppView::Murmure(view),
            web_sys::window().unwrap().performance().unwrap(),
            None,
            ambre_bus::ClipToken::draw([7; 16]),
            crate::host::PasteWiring {
                from_button: paste_rx,
                notices: ambre_canvas::NoticePublisher::new(),
                files: Rc::new(|_, _| ()),
            },
            outbox.clone(),
        )));
        crate::host::wire_pipe(&document(), &pipe, &host);
        let mut keymap = Keymap::new();
        ambre_murmure::ui::commands::bind_keys(&mut keymap);
        crate::platform::install_command_keys(keymap, shell.commands());
        let mut page = Self {
            host,
            outbox,
            to_logic,
            to_view,
            mirror,
            relay,
            fonts,
            cache: ambre_canvas::TextCache::new(),
            width,
            thread: None,
            address,
            _listeners: listeners,
            // Set identities: the colour of a member and of a space comes from its own.
            ada: Id::<User>::from_bytes([1; 16]),
            bruno: Id::<User>::from_bytes([2; 16]),
            space: Id::<Space>::from_bytes([3; 16]),
            segment: Id::<Segment>::from_bytes([4; 16]),
            channels: Channels {
                general: Id::<Channel>::from_bytes([5; 16]),
                sales: Id::<Channel>::from_bytes([6; 16]),
                random: Id::<Channel>::from_bytes([7; 16]),
                board: Id::<Channel>::from_bytes([8; 16]),
                direct: Id::<Channel>::from_bytes([9; 16]),
            },
            messages: HashMap::new(),
            sent: Vec::new(),
            drawn: String::new(),
            clock: 0.0,
        };
        page.fill(role);
        page.settle().await;
        let general = page.channels.general;
        page.show(general).await;
        page.sent.clear();
        page
    }

    /// Hand the page the account, its space, its channels and its members.
    fn fill(&mut self, role: Role) {
        let Channels {
            general,
            sales,
            random,
            board,
            direct,
        } = self.channels;
        let (space, public) = (self.space, ChannelPlace::Public(self.space));
        let listed = |channel_id, place| MemberChannel {
            channel_id,
            place,
            members: None,
        };
        let team = Id::<Category>::mint();
        let entry = |channel_id, title: &str, category, position| CatalogueEntry {
            channel_id,
            name: name(title),
            topic: None,
            category,
            position: ambre_bus::Rank::new(position),
            deleted_at: None,
        };
        let member = |user_id, text: &str| MemberView {
            user_id,
            display_name: person(text),
            presence: Presence::Online,
        };
        let in_space = |event| UiEvent::Space {
            space_id: space,
            event,
        };
        for event in [
            UiEvent::Rest {
                id: None,
                evt: RestEvent::SessionReady {
                    user_id: self.ada,
                    display_name: person("Ada"),
                    email: ambre_core::Email::new("ada@example.org".to_owned()),
                },
            },
            UiEvent::MemberChannels {
                channels: vec![
                    listed(direct, ChannelPlace::Direct),
                    listed(sales, public),
                    listed(board, ChannelPlace::Private(space)),
                    listed(general, public),
                ],
                spaces: vec![space],
                names: Vec::new(),
                peers: Vec::new(),
            },
            in_space(SpaceEvent::Catalogue {
                name: Some(name("Acme")),
                mark: None,
                role,
                categories: vec![CategoryView {
                    id: team,
                    name: name("Team"),
                    position: ambre_bus::Rank::FIRST,
                }],
                channels: vec![
                    entry(random, "random", None, 1),
                    entry(sales, "sales", Some(team), 0),
                    entry(general, "general", None, 0),
                ],
            }),
            in_space(SpaceEvent::Members {
                members: vec![member(self.ada, "Ada"), member(self.bruno, "Bruno")],
            }),
            UiEvent::ChannelActivity {
                channels: vec![ChannelActivity {
                    channel_id: sales,
                    active: ambre_bus::Activity::Active,
                    unread: Some(Count::new(2)),
                    mentions: Some(Count::new(1)),
                }],
            },
        ] {
            self.hear(event);
        }
        for (channel, title) in [(board, "board"), (direct, "Bruno")] {
            let named = MurmureEvent::Named {
                name: Some(name(title)),
            };
            self.tell(channel, named);
        }
    }

    /// Hand one event of the Logic thread to the chrome and to the list.
    fn hear(&self, event: UiEvent) {
        self.mirror.mirror(&event);
        assert!(self.to_view.try_send(event).is_ok(), "the view hears it");
    }

    fn tell(&self, channel_id: Id<Channel>, event: MurmureEvent) {
        self.hear(UiEvent::Channel { channel_id, event });
    }

    /// What a channel answers when the page opens it.
    fn answer_open(&mut self, channel: Id<Channel>) {
        let info = |user_id, text: &str, role| MemberInfo {
            user_id,
            display_name: person(text),
            email: ambre_core::Email::new(format!("{text}@example.org")),
            role,
            standing: MemberStanding::Verified,
            consent: Consent::Accepted,
            avatar: None,
        };
        let members = vec![
            info(self.ada, "Ada", Role::Owner),
            info(self.bruno, "Bruno", Role::Editor),
        ];
        let (ada, bruno, segment) = (self.ada, self.bruno, self.segment);
        let said = self.messages.entry(channel).or_insert_with(|| {
            let mut said: Vec<_> = (0..)
                .zip(SAID)
                .map(|(at, (who, text))| {
                    let author = if who == Who::Ada { ada } else { bruno };
                    message(author, at, text)
                })
                .collect();
            said[0].thread = Some(ThreadHead {
                document: Id::<Document>::mint(),
                replies: Count::new(1),
                last_replier: Some(ada),
                repliers: vec![ada],
                last_reply: Some(said[1].ts),
            });
            said
        });
        let said = said.clone();
        let root = &said[0];
        let head = root.thread.as_ref().unwrap();
        let replies = MurmureEvent::ThreadMessages {
            root: root.id,
            thread: head.document,
            messages: vec![message(ada, 1, "At the west quay")],
            first_unread: None,
        };
        let pins = MurmureEvent::Pins {
            pins: vec![PinView {
                pin: Pin {
                    segment,
                    message: root.id,
                    pinned_at: root.ts,
                },
                shown: PinShown::Message(Box::new(root.clone())),
            }],
        };
        for event in [
            MurmureEvent::Members { members },
            MurmureEvent::SegmentOrder {
                segments: vec![segment],
            },
            MurmureEvent::Messages {
                segment,
                messages: said,
            },
            replies,
            pins,
        ] {
            self.tell(channel, event);
        }
    }

    /// Another member writes `text` in `channel`, which the page holds open.
    pub(super) fn member_says(&mut self, channel: Id<Channel>, text: &str) {
        let at = self.messages[&channel].len() as u64;
        let new = message(self.bruno, at, text);
        let said = self.messages.get_mut(&channel).unwrap();
        said.push(new.clone());
        let messages = MurmureEvent::Messages {
            segment: self.segment,
            messages: vec![new],
        };
        self.tell(channel, messages);
    }

    /// Another member writes in `channel`, which the page does not show.
    pub(super) fn member_writes_in(&self, channel_id: Id<Channel>) {
        self.hear(UiEvent::ChannelActivity {
            channels: vec![ChannelActivity {
                channel_id,
                active: ambre_bus::Activity::Active,
                unread: Some(Count::new(3)),
                mentions: Some(Count::new(1)),
            }],
        });
    }

    /// Open `channel`, as a press on its entry does.
    pub(super) async fn show(&mut self, channel: Id<Channel>) {
        if let Some(command) = self.relay.select(channel) {
            self.outbox
                .send(command.map(ambre_logic::app::AppCommand::embed));
        }
        self.settle().await;
    }

    /// The message `index` of the channel shown.
    pub(super) fn message_ref(&self, index: usize) -> MessageRef {
        let shown = self.shown_channel();
        MessageRef {
            segment: self.segment,
            message: self.messages[&shown][index].id,
        }
    }

    /// The ids of the messages of the channel shown, the oldest first.
    pub(super) fn message_ids(&self) -> Vec<Id<Message>> {
        let shown = self.relay.pane.get_untracked().shown_channel();
        let said = shown.and_then(|channel| self.messages.get(&channel));
        said.into_iter().flatten().map(|said| said.id).collect()
    }

    pub(super) fn shown_channel(&self) -> Id<Channel> {
        self.relay.pane.get_untracked().shown_channel().unwrap()
    }

    pub(super) async fn go_to(&mut self, pane: MurmurePane) {
        self.relay.pane.set(pane);
        self.settle().await;
    }

    /// Bring the focus of the list to its last message, one of Ada, so its bar
    /// shows once the focus rests.
    pub(super) async fn focus_own_message(&mut self) {
        self.press_key("ArrowUp", ModifierKeys::NONE).await;
        self.settle().await;
        let own = |bar: &Option<ambre_murmure::ui::view::RowBar>| {
            bar.as_ref()
                .is_some_and(|bar| bar.target.author == self.ada)
        };
        assert!(self.relay.row_bar.with_untracked(own), "{}", self.drawn);
    }

    fn frame(&mut self) -> bool {
        self.clock += 100.0;
        let mut surface = ambre_draw::testing::RecordingSurface::new();
        {
            let mut host = self.host.borrow_mut();
            let AppView::Murmure(view) = host.view_mut() else {
                panic!("a Murmure page")
            };
            let size = canvas_size();
            view.resize(Size::new(
                Px::<CanvasCss>::new(size.0 as u32),
                Px::<CanvasCss>::new(size.1 as u32),
            ));
            view.set_width(WindowWidth::desktop_if(self.width == Width::Desktop));
            let threaded = matches!(self.relay.pane.get_untracked(), MurmurePane::Thread { .. });
            if threaded && self.thread.is_none() {
                self.thread = Some(view.region(Size::new(Px::new(330), Px::new(600))));
            } else if !threaded {
                self.thread = None;
            }
            for view in [Some(view), self.thread.as_mut()].into_iter().flatten() {
                view.update();
                view.plan_repaint(
                    Instant::<PageLoad>::new(self.clock),
                    ambre_canvas::HudTick::Idle,
                );
                view.paint_content(&mut surface, &mut self.fonts, &mut self.cache, None);
                view.paint_overlay(
                    &mut surface,
                    &mut self.fonts,
                    &mut self.cache,
                    &ambre_canvas::FrameStats::default(),
                );
            }
        }
        // The frame of a composer takes another colour under the focus, which a
        // walk reads on its own.
        let drawn = surface.ops().iter().map(|op| match op {
            DrawOp::StrokePath { bounds, width, .. } => format!("{bounds:?} {width:?}"),
            op => format!("{op:?}"),
        });
        self.drawn = drawn.collect::<Vec<_>>().join(" ");
        self.take_commands()
    }

    fn take_commands(&mut self) -> bool {
        self.outbox.flush();
        let mut took = false;
        while let Ok(command) = self.to_logic.try_recv() {
            took |= !follows(&command);
            if let LogicCommand::OpenChannel { channel_id } = &command {
                self.answer_open(*channel_id);
            }
            self.sent.push(command);
        }
        took
    }

    /// Run frames until the page is quiet.
    pub(super) async fn settle(&mut self) {
        let mut quiet = 0;
        for _ in 0..12 {
            quiet = if self.frame() { 0 } else { quiet + 1 };
            leptos::task::tick().await;
            if quiet == 2 {
                break;
            }
        }
    }

    pub(super) async fn press_key(&mut self, key: &str, mods: Flags<ModifierKeys>) {
        let _ = send_key(&el(".ambre-input"), key, mods);
        self.settle().await;
    }

    /// What the lists show, as the last frame drew them.
    pub(super) fn drawn(&self) -> &str {
        &self.drawn
    }
}

/// The size the page gives the list, or the one of a desktop while it hides it.
fn canvas_size() -> (i32, i32) {
    let canvas = el("#ambre-canvas");
    let cell = canvas.parent_element().unwrap();
    let cell: &web_sys::HtmlElement = cell.unchecked_ref();
    let (wide, tall) = (cell.client_width(), cell.client_height());
    if wide > 0 && tall > 0 {
        (wide, tall)
    } else {
        (800, 600)
    }
}

/// Whether `command` is one the page sends to follow what it shows, and no user
/// asked for.
pub(super) fn follows(command: &LogicCommand) -> bool {
    match command {
        LogicCommand::Channel { command, .. } => matches!(
            command,
            MurmureCommand::MarkRead
                | MurmureCommand::MarkThreadRead { .. }
                | MurmureCommand::Tick { .. }
                | MurmureCommand::Typing { .. }
                | MurmureCommand::ShowPicture { .. }
                | MurmureCommand::ListPins
                | MurmureCommand::ListMembers { .. }
                | MurmureCommand::LoadOlder { .. }
        ),
        LogicCommand::Space { command, .. } => {
            matches!(command, SpaceCommand::RefreshPresence { .. })
        }
        LogicCommand::Rest { cmd, .. } => {
            matches!(cmd, ambre_bus::RestCommand::ListDirectRequests)
        }
        LogicCommand::OpenSpace { .. }
        | LogicCommand::ListMemberChannels
        | LogicCommand::FetchActivity
        | LogicCommand::LoadFonts { .. } => true,
        _ => false,
    }
}
