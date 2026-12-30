// ambre-app/src/shell/murmure_regions_tests.rs
// Browser-tier tests of the Murmure shell at a set width (the Murmure layout
// spec). A width query reads the viewport of the frame it runs in. So each
// test mounts the shell into an iframe of the width it reads.

use super::app_root::MurmureShell;
use ambre_bus::{
    Authored, ChannelActivity, ChannelName, ChannelPlace, DirectPeers, Instant, MemberChannel,
    Mentions, Unread,
};
use ambre_core::Visibility;
use ambre_core::id::{Category, Channel, Id, Message, Segment, Space, User};
use ambre_murmure::chrome::MurmureRelay;
use ambre_murmure::message::{
    CatalogueEntry, CategoryView, ChannelMatches, MemberView, MessageView, Presence, SearchMatch,
    SpaceCommand, SpaceEvent,
};
use ambre_murmure::message::{LogicCommand, MurmureEvent, UiEvent};
use ambre_murmure::ui::channel_menu::Parting;
use ambre_murmure::{MessageRef, MurmurePane};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

/// The shell stylesheet, as the page loads it.
const STYLES: &str = include_str!("../../styles.css");

/// The frame's height.
const HEIGHT: u32 = 400;

/// The width of each body region on screen, zero for one hidden or absent.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Regions {
    sidebar: f64,
    content: f64,
    panel: f64,
}

impl Regions {
    /// Which regions are on screen, in their order.
    fn shown(self) -> (bool, bool, bool) {
        (self.sidebar > 0.0, self.content > 0.0, self.panel > 0.0)
    }
}

/// A Murmure shell mounted in a frame of `width` pixels.
struct Frame {
    frame: web_sys::HtmlIFrameElement,
    inner: web_sys::Document,
    pane: RwSignal<MurmurePane>,
    relay: MurmureRelay,
    /// What the channel list sent the Logic thread, in order.
    sent: RwSignal<Vec<LogicCommand>>,
    /// Each change of the account the page asked for, in order.
    settings: RwSignal<Vec<ambre_client_core::SettingChange>>,
    /// The channel settings of the account, which a test answers by hand.
    prefs: RwSignal<ambre_client_core::ChannelPrefs>,
    /// The invite link the toolbar shows, none at first.
    invite_link: RwSignal<Option<super::InviteLink>>,
    /// Unmounts the shell on drop.
    _handle: Box<dyn std::any::Any>,
}

impl Frame {
    /// The shell on `pane`, its channel named `general`.
    async fn new(width: u32, pane: MurmurePane) -> Self {
        let relay = MurmureRelay::new();
        relay.pane.set(pane);
        if let Some(channel) = pane.shown_channel() {
            relay.sidebar.update(|s| {
                s.set_name(
                    channel,
                    Some(ambre_core::Validated::<ambre_core::Name>::parse("general").unwrap()),
                )
            });
        }
        Self::with(width, relay).await
    }

    async fn with(width: u32, relay: MurmureRelay) -> Self {
        Self::sized(width, HEIGHT, relay).await
    }

    /// The shell in a frame of `width` by `height` pixels.
    async fn sized(width: u32, height: u32, relay: MurmureRelay) -> Self {
        let frame: web_sys::HtmlIFrameElement = document()
            .create_element("iframe")
            .unwrap()
            .dyn_into()
            .unwrap();
        let style = format!("width:{width}px;height:{height}px;border:0");
        frame.set_attribute("style", &style).unwrap();
        document().body().unwrap().append_child(&frame).unwrap();
        let inner = frame.content_document().unwrap();
        // The colour tokens, then the shell sheet, as the page loads them.
        for css in [ambre_canvas::theme::THEME_CSS, STYLES] {
            let sheet = inner.create_element("style").unwrap();
            sheet.set_text_content(Some(css));
            inner.head().unwrap().append_child(&sheet).unwrap();
        }
        let fill = inner.create_element("style").unwrap();
        fill.set_text_content(Some("html,body{margin:0;height:100%}"));
        inner.head().unwrap().append_child(&fill).unwrap();

        let sent = RwSignal::new(Vec::new());
        let send = Callback::new(move |command| sent.update(|s| s.push(command)));
        let settings = RwSignal::new(Vec::new());
        let on_setting = Callback::new(move |change| settings.update(|s| s.push(change)));
        let prefs = RwSignal::new(ambre_client_core::ChannelPrefs::default());
        // No invite was made, so the toolbar shows no link.
        let invite_link = RwSignal::new(None);
        let window = frame.content_window().unwrap();
        let handle = mount_to(inner.body().unwrap(), move || {
            // Leptos mounts under an element of its own realm alone, and the body
            // of a frame is not one.
            view! {
                <div style="display:contents">
                    <MurmureShell relay=relay send=send on_command=Callback::new(|_| {}) invite_link=invite_link cover=RwSignal::new(ambre_client_core::cover::Cover::default()) window=window.clone() channel_prefs=Signal::from(prefs) on_setting=on_setting>
                        <span class="title">"Ambre"</span>
                    </MurmureShell>
                </div>
            }
        });
        leptos::task::tick().await;
        Self {
            frame,
            inner,
            pane: relay.pane,
            relay,
            sent,
            settings,
            prefs,
            invite_link,
            _handle: Box::new(handle),
        }
    }

    /// Hand the relay one event, as the per-frame loop does, and return the
    /// commands it answers.
    /// Every listing of the channels also asks for the direct message
    /// requests (`MURMURE-901`), which these tests never answer: the commands
    /// returned leave that ask out.
    async fn absorb(&self, ev: UiEvent) -> Vec<LogicCommand> {
        let mut commands = self.relay.absorb(&ev);
        commands.retain(|c| {
            !matches!(
                c,
                LogicCommand::Rest {
                    cmd: ambre_bus::RestCommand::ListDirectRequests,
                    ..
                }
            )
        });
        leptos::task::tick().await;
        commands
    }

    /// The text of every element `selector` names, in order.
    fn texts(&self, selector: &str) -> Vec<String> {
        let list = self.inner.query_selector_all(selector).unwrap();
        (0..list.length())
            .filter_map(|i| list.item(i)?.text_content())
            .collect()
    }

    /// The sidebar entry of the channel named `name`.
    fn entry(&self, name: &str) -> web_sys::HtmlElement {
        let list = self.inner.query_selector_all(".murmure-entry").unwrap();
        (0..list.length())
            .filter_map(|i| list.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
            .find(|el| {
                el.query_selector(".murmure-entry-name")
                    .unwrap()
                    .and_then(|n| n.text_content())
                    .as_deref()
                    == Some(name)
            })
            .unwrap_or_else(|| panic!("{name} is in the sidebar"))
    }

    async fn select(&self, name: &str) {
        self.entry(name).click();
        leptos::task::tick().await;
    }
}

/// A space of one category, `general` outside it and `sales` in it, with
/// `random` to join; a private `board` and a direct message. The user
/// belongs to all but `random`.
struct Acme {
    space: Id<Space>,
    general: Id<Channel>,
    sales: Id<Channel>,
    random: Id<Channel>,
    board: Id<Channel>,
    direct: Id<Channel>,
}

impl Acme {
    fn new() -> Self {
        Self {
            space: Id::<Space>::mint(),
            general: Id::<Channel>::mint(),
            sales: Id::<Channel>::mint(),
            random: Id::<Channel>::mint(),
            board: Id::<Channel>::mint(),
            direct: Id::<Channel>::mint(),
        }
    }

    fn members(&self, also: &[Id<Channel>]) -> UiEvent {
        let public = ChannelPlace::Public(self.space);
        let mut channels = vec![
            MemberChannel {
                channel_id: self.direct,
                place: ChannelPlace::Direct,
                members: None,
            },
            MemberChannel {
                channel_id: self.sales,
                place: public,
                members: None,
            },
            MemberChannel {
                channel_id: self.board,
                place: ChannelPlace::Private(self.space),
                members: None,
            },
            MemberChannel {
                channel_id: self.general,
                place: public,
                members: None,
            },
        ];
        channels.extend(also.iter().map(|&channel_id| MemberChannel {
            channel_id,
            place: public,
            members: None,
        }));
        UiEvent::MemberChannels {
            channels,
            spaces: vec![self.space],
            names: Vec::new(),
            peers: Vec::new(),
        }
    }

    fn catalogue(&self) -> UiEvent {
        self.catalogue_as(ambre_bus::Role::Viewer)
    }

    /// The catalogue of the space, the user holding `role` in it.
    fn catalogue_as(&self, role: ambre_bus::Role) -> UiEvent {
        let team = Id::<Category>::mint();
        let entry = |channel_id, name: &str, category, position: u32| CatalogueEntry {
            channel_id,
            name: ambre_core::Validated::<ambre_core::Name>::parse(name).unwrap(),
            topic: None,
            category,
            position: ambre_bus::Rank::new(position),
            deleted_at: None,
        };
        UiEvent::Space {
            space_id: self.space,
            event: SpaceEvent::Catalogue {
                name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Acme").unwrap()),
                mark: None,
                role,
                categories: vec![CategoryView {
                    id: team,
                    name: ambre_core::Validated::<ambre_core::Name>::parse("Team").unwrap(),
                    position: ambre_bus::Rank::FIRST,
                }],
                channels: vec![
                    entry(self.random, "random", None, 1),
                    entry(self.sales, "sales", Some(team), 0),
                    entry(self.general, "general", None, 0),
                ],
            },
        }
    }

    /// The sidebar of a desktop, filled as at start.
    async fn frame(&self) -> Frame {
        self.frame_at(1025).await
    }

    /// The sidebar in a window of `width` pixels, filled as at start.
    async fn frame_at(&self, width: u32) -> Frame {
        let frame = Frame::with(width, MurmureRelay::new()).await;
        let opened = frame.absorb(self.members(&[])).await;
        assert!(
            matches!(opened[..], [LogicCommand::OpenSpace { space_id }] if space_id == self.space),
            "the space opens once, for its catalogue: {opened:?}"
        );
        assert!(frame.absorb(self.catalogue()).await.is_empty());
        frame
    }
}

fn activity(
    channel_id: Id<Channel>,
    active: ambre_bus::Activity,
    counts: Option<(u32, u32)>,
) -> UiEvent {
    UiEvent::ChannelActivity {
        channels: vec![ChannelActivity {
            channel_id,
            active,
            unread: counts.map(|(m, _)| ambre_core::Count::<Unread>::new(m)),
            mentions: counts.map(|(_, n)| ambre_core::Count::<Mentions>::new(n)),
        }],
    }
}

impl Frame {
    /// The element `selector` names, if it is in the frame.
    fn query(&self, selector: &str) -> Option<web_sys::Element> {
        self.inner.query_selector(selector).unwrap()
    }

    fn query_all_len(&self, selector: &str) -> u32 {
        self.inner.query_selector_all(selector).unwrap().length()
    }

    fn width_of(&self, selector: &str) -> f64 {
        self.query(selector)
            .map_or(0.0, |el| el.get_bounding_client_rect().width())
    }

    async fn regions(&self) -> Regions {
        leptos::task::tick().await;
        let _ = self.frame.offset_width();
        Regions {
            sidebar: self.width_of(".ambre-sidebar"),
            content: self.width_of(".ambre-content"),
            panel: self.width_of(".ambre-panel"),
        }
    }

    async fn click(&self, selector: &str) {
        let el: web_sys::HtmlElement = self
            .query(selector)
            .unwrap_or_else(|| panic!("{selector} is on screen"))
            .dyn_into()
            .unwrap();
        el.click();
        leptos::task::tick().await;
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.frame.remove();
    }
}

fn channel() -> MurmurePane {
    MurmurePane::channel(Id::<Channel>::mint())
}

fn thread() -> MurmurePane {
    MurmurePane::Thread {
        channel: Id::<Channel>::mint(),
        root: MessageRef {
            segment: Id::<Segment>::mint(),
            message: Id::<Message>::mint(),
        },
    }
}

/// Over the desktop width, the sidebar, the channel and an open thread sit
/// side by side (`MURMURE-158`). The widest tablet still shows two.
#[wasm_bindgen_test]
async fn a_desktop_shows_the_sidebar_the_channel_and_the_thread_side_by_side() {
    let frame = Frame::new(1025, thread()).await;
    assert_eq!(frame.regions().await.shown(), (true, true, true));
    let frame = Frame::new(1024, thread()).await;
    assert_eq!(frame.regions().await.shown(), (true, false, true));
}

/// Over the desktop width the docked thread takes the column of the mockup:
/// 330 pixels wide with its border. The channel takes the rest
/// (`MURMURE-855`). The member list takes the same column.
#[wasm_bindgen_test]
async fn the_docked_thread_takes_a_column_330_pixels_wide() {
    for width in [1025, 1400] {
        let frame = Frame::new(width, thread()).await;
        let regions = frame.regions().await;
        assert!(
            (regions.panel - 330.0).abs() < 0.5,
            "{width}: {}",
            regions.panel
        );
        assert!(
            (regions.sidebar + regions.content + regions.panel - f64::from(width)).abs() < 1.0,
            "{width}: the channel takes the rest"
        );
    }
    let frame = Frame::new(1100, thread()).await;
    frame.pane.set(MurmurePane::Members {
        channel: Id::<Channel>::mint(),
    });
    let regions = frame.regions().await;
    assert!((regions.panel - 330.0).abs() < 0.5, "the member list");
}

/// The channel and the thread are two canvases, one in each cell, and each
/// is as wide as its own cell (`MURMURE-421`). The member list in the panel
/// holds no canvas.
#[wasm_bindgen_test]
async fn the_channel_and_the_thread_are_each_a_canvas_of_their_cell() {
    let frame = Frame::new(1100, thread()).await;
    let regions = frame.regions().await;
    let canvases = frame.inner.query_selector_all("canvas").unwrap();
    assert_eq!(canvases.length(), 2);
    let panel = format!(".ambre-panel #{}", crate::host::THREAD_CANVAS);
    assert_eq!(
        frame.width_of(".ambre-content > #ambre-canvas"),
        regions.content
    );
    assert_eq!(
        frame.width_of(&panel),
        regions.panel - 1.0,
        "less its border"
    );
    assert_ne!(regions.content, regions.panel);
    // The thread takes its own keys, so a screen reader hands it the arrows
    // (`MURMURE-510`).
    let thread = frame.query(&panel).expect("the thread's canvas");
    assert_eq!(thread.get_attribute("tabindex").as_deref(), Some("0"));
    assert_eq!(thread.get_attribute("role").as_deref(), Some("application"));
    assert_eq!(
        thread.get_attribute("aria-label").as_deref(),
        Some("Thread")
    );

    let channel = Id::<Channel>::mint();
    frame.pane.set(MurmurePane::Members { channel });
    leptos::task::tick().await;
    assert!(frame.query(&panel).is_none());
    assert_eq!(
        frame.inner.query_selector_all("canvas").unwrap().length(),
        1
    );
}

/// Between the phone and the desktop widths, an open thread replaces the
/// channel, and the back control shows the channel again (`MURMURE-159`).
#[wasm_bindgen_test]
async fn a_tablet_thread_replaces_the_channel_with_a_way_back() {
    for width in [600, 1024] {
        let frame = Frame::new(width, thread()).await;
        assert_eq!(
            frame.regions().await.shown(),
            (true, false, true),
            "{width} px"
        );
        frame.click(".murmure-back").await;
        assert_eq!(
            frame.regions().await.shown(),
            (true, true, false),
            "{width} px"
        );
    }
}

/// Under the phone width, Murmure shows one view at a time: the channel
/// list, a channel or a thread (`MURMURE-160`).
#[wasm_bindgen_test]
async fn a_phone_shows_one_view_at_a_time() {
    for width in [360, 599] {
        for (pane, shown) in [
            (MurmurePane::ChannelList, (true, false, false)),
            (channel(), (false, true, false)),
            (thread(), (false, false, true)),
        ] {
            let frame = Frame::new(width, pane).await;
            let regions = frame.regions().await;
            assert_eq!(regions.shown(), shown, "{width} px, {pane:?}");
            let on_screen = [regions.sidebar, regions.content, regions.panel];
            assert!(
                on_screen.contains(&f64::from(width)),
                "the one view fills the {width} px window"
            );
        }
    }
}

/// A region collapses at a narrow width, never disappears (`MURMURE-161`).
/// The fold control shows at every width the sidebar sits beside the channel,
/// and the folded sidebar is a strip that unfolds again. A phone lays out no
/// fold control, and keeps its channel list whole under a fold. It reaches the
/// list from the channel through the back control.
#[wasm_bindgen_test]
async fn a_region_collapses_and_never_disappears() {
    for width in [800, 1025, 1440] {
        let frame = Frame::new(width, channel()).await;
        assert_ne!(
            frame.style_of(".ambre-sidebar-fold", "display"),
            "none",
            "{width} px"
        );
        let open = frame.regions().await.sidebar;
        frame.click(".ambre-sidebar-fold").await;
        let strip = frame.regions().await.sidebar;
        assert!(
            strip > 0.0 && strip < open,
            "the folded sidebar is a strip at {width} px"
        );
        assert!(frame.query(".ambre-sidebar-fold").is_some());
        frame.click(".ambre-sidebar-fold").await;
        assert_eq!(frame.regions().await.sidebar, open, "{width} px");
    }

    let frame = Frame::new(360, channel()).await;
    assert!(
        frame.query(".ambre-sidebar").is_some(),
        "the list stays mounted"
    );
    assert_eq!(frame.style_of(".ambre-sidebar-fold", "display"), "none");
    // A fold the account holds from a wider window leaves the phone list whole.
    frame.click(".ambre-sidebar-fold").await;
    frame.click(".murmure-back").await;
    assert_eq!(frame.regions().await.shown(), (true, false, false));
    assert!(
        frame.width_of(".ambre-sidebar-body") > 0.0
            && frame
                .query(".ambre-sidebar-body")
                .map_or(0.0, |b| b.get_bounding_client_rect().height())
                > 0.0,
        "the folded phone list keeps its body"
    );
}

/// The layout reads the three widths of the adaptive layout: each region
/// flips exactly at 600 and at 1025 pixels (`MURMURE-162`).
#[wasm_bindgen_test]
async fn the_layout_reads_the_three_widths() {
    for (width, shown) in [
        (599, (false, true, false)),
        (600, (true, true, false)),
        (1024, (true, true, false)),
        (1025, (true, true, false)),
    ] {
        let frame = Frame::new(width, channel()).await;
        assert_eq!(
            frame.regions().await.shown(),
            shown,
            "{width} px, a channel"
        );
    }
    for (width, shown) in [
        (599, (false, false, true)),
        (600, (true, false, true)),
        (1024, (true, false, true)),
        (1025, (true, true, true)),
    ] {
        let frame = Frame::new(width, thread()).await;
        assert_eq!(frame.regions().await.shown(), shown, "{width} px, a thread");
    }
}

/// Back from a thread shows its channel at the root message, then the list
/// (`MURMURE-168`). The back control writes the pane alone: the shell holds
/// no command sender, so going back moves no read cursor (`MURMURE-169`).
#[wasm_bindgen_test]
async fn back_shows_the_channel_at_the_root_then_the_list() {
    let pane = thread();
    let MurmurePane::Thread { channel, root } = pane else {
        panic!("a thread pane")
    };
    let frame = Frame::new(360, pane).await;
    frame.click(".murmure-back").await;
    assert_eq!(
        frame.pane.get_untracked(),
        MurmurePane::Channel {
            channel,
            at: Some(root)
        }
    );
    frame.click(".murmure-back").await;
    assert_eq!(frame.pane.get_untracked(), MurmurePane::ChannelList);
    assert!(
        frame.query(".murmure-back").is_none(),
        "the list is the first pane"
    );
}

/// The command bar holds the channel header, and no status bar row exists
/// (`MURMURE-428`, `MURMURE-429`).
#[wasm_bindgen_test]
async fn the_command_bar_holds_the_channel_header_and_no_status_bar_shows() {
    let frame = Frame::new(1025, channel()).await;
    let name = frame
        .query(".ambre-commandbar > .murmure-channel-header .murmure-channel-name")
        .expect("the channel header is in the command bar");
    assert_eq!(name.text_content().as_deref(), Some("general"));
    assert!(frame.query(".ambre-statusbar").is_none());
    assert!(frame.query(".ambre-formulabar").is_none());
    assert!(frame.query(".ambre-tabstrip").is_none());
}

/// The call controls of the header (`MURMURE-603`, `MURMURE-605`, `MURMURE-602`). A shown
/// channel offers the call button. A call offers mute and hang up in its place. Each is a
/// button with an accessible name that takes the focus, and mute carries its pressed state. A refusal
/// of the microphone reads as an alert beside the call button.
#[wasm_bindgen_test]
async fn the_call_controls_name_themselves_and_take_the_focus() {
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone, MicrophoneRefusal};
    let frame = Frame::new(1025, channel()).await;
    let phase = crate::call::phase();
    let named = |selector: &str| {
        let button: web_sys::HtmlElement = frame
            .query(&format!(".murmure-channel-header {selector}"))
            .unwrap_or_else(|| panic!("{selector} is in the header"))
            .dyn_into()
            .unwrap();
        assert_eq!(button.tag_name(), "BUTTON", "{selector}");
        button.focus().unwrap();
        assert_eq!(
            frame.inner.active_element().as_ref(),
            Some(button.unchecked_ref::<web_sys::Element>()),
            "{selector} takes the focus"
        );
        button.get_attribute("aria-label").unwrap_or_default()
    };
    assert_eq!(named(".murmure-call-start"), "Start a call");
    assert!(frame.query(".murmure-call-mute").is_none());

    phase.set(CallPhase::InCall(Microphone::Live));
    leptos::task::tick().await;
    assert!(
        frame.query(".murmure-call-start").is_none(),
        "no call button in a call"
    );
    assert_eq!(named(".murmure-call-mute"), "Mute");
    assert_eq!(named(".murmure-call-hang-up"), "Hang up");
    let pressed = || {
        frame
            .query(".murmure-call-mute")
            .and_then(|b| b.get_attribute("aria-pressed"))
    };
    assert_eq!(pressed().as_deref(), Some("false"));
    // A press of mute with no track still flips the state the header reads.
    frame.click(".murmure-call-mute").await;
    assert_eq!(pressed().as_deref(), Some("true"));
    frame.click(".murmure-call-mute").await;
    assert_eq!(pressed().as_deref(), Some("false"));

    phase.set(CallPhase::Refused(MicrophoneRefusal::Blocked));
    leptos::task::tick().await;
    let refusal = frame
        .query(".murmure-channel-header .murmure-call-refusal")
        .expect("the refusal shows");
    assert_eq!(refusal.get_attribute("role").as_deref(), Some("alert"));
    assert_eq!(
        refusal.text_content().as_deref(),
        Some(MicrophoneRefusal::Blocked.notice())
    );
    assert_eq!(named(".murmure-call-start"), "Start a call");
    phase.set(CallPhase::Idle);
}

/// The icons alone of `root`: each reaches a command of the Murmure table, and the probe of
/// untipped icons reads none (`CHROME-185`, `MURMURE-730`). The count of the icons read.
fn every_icon_reaches_a_call_command(root: &web_sys::Element) -> u32 {
    use ambre_chrome::commands::Reach;
    use ambre_murmure::ui::commands::COMMANDS;
    assert_eq!(
        ambre_chrome::untipped_icons(root, COMMANDS),
        Vec::<String>::new()
    );
    let icons = root.query_selector_all("button.ambre-icon-button").unwrap();
    for at in 0..icons.length() {
        let icon: web_sys::Element = icons.item(at).unwrap().unchecked_into();
        let marker = icon.get_attribute("data-reach").unwrap_or_default();
        assert!(
            COMMANDS
                .iter()
                .any(|c| Reach::Command(c.id).matches_marker(&marker)),
            "{}",
            icon.outer_html()
        );
    }
    icons.length()
}

/// Each icon of the call controls, of the call bubble and of the ring reaches a command of the
/// Murmure table (`MURMURE-730`). Its tooltip names that command (`CHROME-185`, `CHROME-186`). A
/// toggle names the command its press runs now: mute reads Unmute once muted (`CHROME-256`).
#[wasm_bindgen_test]
async fn each_icon_of_the_call_names_its_command_in_a_tooltip() {
    use super::call_bar::{CallFloat, RingAlert};
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    use ambre_murmure::ui::call_ring::{Incoming, Ring};
    let frame = Frame::new(1025, channel()).await;
    let (phase, participants) = (crate::call::phase(), crate::call_volumes::participants());
    let bar = || {
        frame
            .query(".murmure-channel-header .murmure-call")
            .unwrap()
    };
    // Out of a call the header offers no control of the devices (`MURMURE-845`).
    assert_eq!(every_icon_reaches_a_call_command(&bar()), 1, "start alone");

    phase.set(CallPhase::InCall(Microphone::Live));
    participants.set((0..12).map(|_| Id::<User>::mint()).collect());
    crate::call_stage::roster().set(ambre_chrome::Openness::Open);
    leptos::task::tick().await;
    // Participants, two pages, fill, camera, share, mute, hang up and a pin each. A chevron of
    // the devices sits beside mute and one beside the camera (`MURMURE-845`).
    assert_eq!(every_icon_reaches_a_call_command(&bar()), 22);
    let mute = |attribute: &str| {
        frame
            .query(".murmure-channel-header .murmure-call-mute")
            .and_then(|b| b.get_attribute(attribute))
            .unwrap_or_default()
    };
    assert_eq!(mute("aria-label"), "Mute");
    frame.click(".murmure-call-mute").await;
    assert_eq!(mute("aria-label"), "Unmute");
    assert_eq!(mute("aria-pressed"), "true");
    every_icon_reaches_a_call_command(&bar());

    // The bubble away from the channel of the call, and the ring.
    let root = frame.inner.create_element("div").unwrap();
    frame.inner.body().unwrap().append_child(&root).unwrap();
    let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
    let relay = frame.relay;
    let away = Id::<Channel>::mint();
    crate::call::where_from().set(Some((away, crate::host::now())));
    crate::call_ring::ring().set(Ring::Incoming(Incoming {
        call: Id::<ambre_core::id::Call>::mint(),
        channel: away,
        caller: None,
        since: Instant::<Authored>::new(0),
        until: Instant::<Authored>::new(u64::MAX),
    }));
    let float_phase = Signal::from(phase.clone());
    let handle = mount_to(root.clone().unchecked_into(), move || {
        view! {
            <CallFloat pane=relay.pane phase=float_phase relay=relay cover=cover />
            <RingAlert relay=relay />
        }
    });
    leptos::task::tick().await;
    // Mute, camera, their two chevrons of the devices (`MURMURE-845`), share, the way back and
    // hang up; accept and decline.
    assert_eq!(every_icon_reaches_a_call_command(&root), 9);

    drop(handle);
    root.remove();
    crate::call_ring::ring().set(Ring::Quiet);
    crate::call::where_from().set(None);
    crate::call_stage::roster().set(ambre_chrome::Openness::Closed);
    participants.set(Vec::new());
    phase.set(CallPhase::Idle);
}

/// A page of any kind that a call may ring: the alert and the toasts, beside what the page
/// shows. The alert sends its commands through the second value.
struct Rung {
    root: web_sys::Element,
    logic: ambre_bus::conduit::Receiver<ambre_logic::app::LogicCommand>,
    _mounted: Box<dyn std::any::Any>,
}

impl Rung {
    fn mount(frame: &Frame, answers: crate::call_ring::Answers) -> Self {
        let (to_logic, logic) = ambre_bus::conduit::local(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let toasts = ambre_chrome::Toasts::new();
        let relay = frame.relay;
        crate::call_ring::install(
            crate::outbox::ShellOutbox::new(to_logic),
            relay,
            toasts,
            answers,
        );
        // The page of the test makes the root, as Leptos makes every other element. An element of
        // the frame's own realm is no `Element` to Leptos, which then swaps no view in it.
        let root = document().create_element("div").unwrap();
        frame.inner.body().unwrap().append_child(&root).unwrap();
        let mounted = mount_to(root.clone().unchecked_into(), move || {
            view! {
                <super::call_bar::RingAlert relay=relay />
                <ambre_chrome::ToastHost toasts=toasts />
            }
        });
        Self {
            root,
            logic,
            _mounted: Box::new(mounted),
        }
    }

    /// The cue of a call that starts now.
    fn cue(kind: ambre_bus::CueKind) -> ambre_bus::CallCue {
        ambre_bus::CallCue {
            call: Id::<ambre_core::id::Call>::mint(),
            kind,
            at: Instant::<Authored>::new(js_sys::Date::now() as u64),
        }
    }

    /// The text of the toasts.
    fn toasts(&self) -> String {
        self.root
            .query_selector(".ambre-toasts")
            .unwrap()
            .and_then(|host| host.text_content())
            .unwrap_or_default()
    }
}

impl Drop for Rung {
    fn drop(&mut self) {
        crate::call_ring::ring().set(ambre_murmure::ui::call_ring::Ring::Quiet);
        self.root.remove();
    }
}

/// The ring alert of a call (`MURMURE-641`, `MURMURE-646`). A ring cue of a public channel
/// rings nothing. A ring cue of the direct message shows the alert. Its title reads as an
/// alert. Accept and decline are buttons with an accessible name, and each takes the focus. A
/// press of decline ends the ring, and the alert goes.
#[wasm_bindgen_test]
async fn the_ring_alert_names_the_caller_and_offers_accept_and_decline() {
    use ambre_murmure::ui::call_ring::Ring;
    let acme = Acme::new();
    let frame = acme.frame().await;
    let page = Rung::mount(&frame, crate::call_ring::Answers::Here);
    let ring = crate::call_ring::ring();
    let cue = Rung::cue(ambre_bus::CueKind::Ring);
    crate::call_ring::heard(&frame.relay, acme.general, cue);
    leptos::task::tick().await;
    assert!(
        frame.query(".murmure-ring").is_none(),
        "a channel rings nothing"
    );
    crate::call_ring::heard(&frame.relay, acme.direct, cue);
    leptos::task::tick().await;
    let title = frame
        .query(".murmure-ring .murmure-ring-title")
        .expect("the alert shows");
    assert_eq!(title.get_attribute("role").as_deref(), Some("alert"));
    assert_eq!(title.text_content().as_deref(), Some("Incoming call"));
    for (selector, name) in [
        (".murmure-ring-accept", "Accept the call"),
        (".murmure-ring-decline", "Decline the call"),
    ] {
        let button: web_sys::HtmlElement = frame
            .query(&format!(".murmure-ring {selector}"))
            .unwrap_or_else(|| panic!("{selector} is in the alert"))
            .dyn_into()
            .unwrap();
        assert_eq!(button.tag_name(), "BUTTON", "{selector}");
        assert_eq!(button.get_attribute("aria-label").as_deref(), Some(name));
        button.focus().unwrap();
        assert_eq!(
            frame.inner.active_element().as_ref(),
            Some(button.unchecked_ref::<web_sys::Element>()),
            "{selector} takes the focus"
        );
    }
    frame.click(".murmure-ring-decline").await;
    assert_eq!(ring.get_untracked(), Ring::Quiet, "decline ends the ring");
    assert!(frame.query(".murmure-ring").is_none(), "the alert goes");
    let declined = page.logic.try_iter().any(|command| {
        matches!(
            command,
            ambre_bus::LogicCommand::Channel {
                channel_id,
                command: ambre_murmure::message::MurmureCommand::DeclineCall { call, .. },
            } if channel_id == acme.direct && call == cue.call
        )
    });
    assert!(
        declined,
        "decline writes the decline of the call into its direct message"
    );
}

/// `MURMURE-1009`, `MURMURE-1011`: a page that shows a document answers in a new tab of Murmure,
/// and joins nothing itself. The address of the tab names no call. The storage the browser copies
/// into the tab names it, and this page keeps none of it. `MURMURE-1010`: the other tabs hear
/// that the call was answered.
#[wasm_bindgen_test]
async fn a_document_page_answers_in_a_new_tab_of_murmure() {
    use ambre_murmure::ui::call_controls::CallPhase;
    let acme = Acme::new();
    let frame = acme.frame().await;
    let _page = Rung::mount(&frame, crate::call_ring::Answers::InNewTab);
    let window = web_sys::window().expect("a window");
    let key = wasm_bindgen::JsValue::from_str("open");
    let original = js_sys::Reflect::get(&window, &key).expect("window.open");
    let recorder = js_sys::Function::new_with_args(
        "url, target",
        "globalThis.__ringOpened = [url, target, sessionStorage.getItem('ambre.ring.channel'), \
           sessionStorage.getItem('ambre.ring.call')]; return null;",
    );
    js_sys::Reflect::set(&window, &key, &recorder).expect("a writable open");
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let hears = std::rc::Rc::clone(&heard);
    let other = web_sys::BroadcastChannel::new("ambre.ring").expect("a channel");
    let listener =
        wasm_bindgen::closure::Closure::<dyn FnMut(_)>::new(move |event: web_sys::MessageEvent| {
            hears.borrow_mut().extend(event.data().as_string());
        });
    other.set_onmessage(Some(listener.as_ref().unchecked_ref()));

    let cue = Rung::cue(ambre_bus::CueKind::Ring);
    crate::call_ring::heard(&frame.relay, acme.direct, cue);
    leptos::task::tick().await;
    frame.click(".murmure-ring-accept").await;
    js_sys::Reflect::set(&window, &key, &original).expect("open restored");

    let opened = js_sys::Reflect::get(&window, &"__ringOpened".into()).expect("a record");
    let opened: Vec<String> = js_sys::Array::from(&opened)
        .iter()
        .filter_map(|v| v.as_string())
        .collect();
    assert_eq!(
        opened,
        [
            "/murmure".to_owned(),
            "_blank".to_owned(),
            acme.direct.to_string(),
            cue.call.to_string()
        ]
    );
    let kept = window.session_storage().unwrap().unwrap();
    for key in ["ambre.ring.channel", "ambre.ring.call"] {
        assert_eq!(kept.get_item(key).unwrap(), None, "{key} stays here");
    }
    assert_eq!(crate::call::phase().get_untracked(), CallPhase::Idle);
    assert!(frame.query(".murmure-ring").is_none(), "the alert goes");
    crate::call_ring::a_moment().await;
    other.close();
    assert_eq!(*heard.borrow(), [format!("answered {}", cue.call)]);
}

/// `MURMURE-1010`, `MURMURE-1012`: an answer on another page takes the alert away with no word.
/// A call the caller gave up on leaves one line, with the way to write back. A line another page
/// said already is not said again.
#[wasm_bindgen_test]
async fn a_missed_call_leaves_one_line_and_an_answered_one_none() {
    use ambre_bus::CueKind;
    let acme = Acme::new();
    let frame = acme.frame().await;
    let page = Rung::mount(&frame, crate::call_ring::Answers::Here);
    let other = web_sys::BroadcastChannel::new("ambre.ring").expect("a channel");
    let hear = |cue| crate::call_ring::heard(&frame.relay, acme.direct, cue);
    let settle = || crate::call_ring::a_moment();

    let answered = Rung::cue(CueKind::Ring);
    hear(answered);
    leptos::task::tick().await;
    assert!(frame.query(".murmure-ring").is_some());
    other
        .post_message(&format!("answered {}", answered.call).into())
        .unwrap();
    settle().await;
    assert!(frame.query(".murmure-ring").is_none(), "answered elsewhere");
    assert_eq!(page.toasts(), "");

    // The relay names the call another device of the user took. The page was in a call of that
    // conversation before, which ended: the next one still rings.
    crate::call::where_from().set(Some((acme.direct, crate::host::now())));
    let elsewhere = Rung::cue(CueKind::Ring);
    hear(elsewhere);
    leptos::task::tick().await;
    assert!(frame.query(".murmure-ring").is_some());
    crate::call_ring::answered(elsewhere.call);
    crate::call::where_from().set(None);
    leptos::task::tick().await;
    assert!(frame.query(".murmure-ring").is_none(), "another device");
    assert_eq!(page.toasts(), "");

    let missed = Rung::cue(CueKind::Ring);
    let gives_up = ambre_bus::CallCue {
        kind: CueKind::End,
        ..missed
    };
    hear(missed);
    hear(gives_up);
    leptos::task::tick().await;
    let hour = ambre_chrome::moment_of(missed.at);
    assert!(
        page.toasts()
            .contains(&format!("You missed a call at {hour}.")),
        "{}",
        page.toasts()
    );
    frame.click(".ambre-toast-action").await;
    assert_eq!(
        frame.relay.pane.get_untracked().shown_channel(),
        Some(acme.direct),
        "the press writes back"
    );

    frame.select("general").await;
    let told = Rung::cue(CueKind::Ring);
    hear(told);
    other
        .post_message(&format!("told {}", told.call).into())
        .unwrap();
    settle().await;
    hear(ambre_bus::CallCue {
        kind: CueKind::End,
        ..told
    });
    leptos::task::tick().await;
    other.close();
    assert_eq!(page.toasts(), "", "another page said it");
}

/// The notice of a ring that ended with no answer (`MURMURE-645`). It is a status beside the
/// call button, and it names a decline apart from no answer.
#[wasm_bindgen_test]
async fn the_header_says_why_a_call_rang_with_no_answer() {
    use ambre_murmure::ui::call_ring::Unanswered;
    let frame = Frame::new(1025, channel()).await;
    let unanswered = crate::call_ring::unanswered();
    assert!(frame.query(".murmure-call-unanswered").is_none());
    for why in [Unanswered::Declined, Unanswered::NoAnswer] {
        unanswered.set(Some(why));
        leptos::task::tick().await;
        let notice = frame
            .query(".murmure-channel-header .murmure-call-unanswered")
            .expect("the notice shows");
        assert_eq!(notice.get_attribute("role").as_deref(), Some("status"));
        assert_eq!(notice.text_content().as_deref(), Some(why.notice()));
        assert!(
            frame.query(".murmure-call-start").is_some(),
            "the call button stays"
        );
    }
    crate::call_ring::clear_notice();
    leptos::task::tick().await;
    assert!(frame.query(".murmure-call-unanswered").is_none());
}

/// The camera button of a call (`MURMURE-624`, `MURMURE-623`). A call offers it beside mute. It
/// is a button with an accessible name that takes the focus, and carries its pressed state. A
/// refused camera reads as an alert, and the call keeps mute and hang up.
#[wasm_bindgen_test]
async fn the_camera_button_names_itself_and_carries_its_pressed_state() {
    use ambre_murmure::ui::call_controls::{CallPhase, Camera, CameraRefusal, Microphone};
    let frame = Frame::new(1025, channel()).await;
    let (phase, camera) = (crate::call::phase(), crate::call::camera());
    assert!(
        frame.query(".murmure-call-camera").is_none(),
        "no camera button out of a call"
    );
    phase.set(CallPhase::InCall(Microphone::Live));
    leptos::task::tick().await;
    let button: web_sys::HtmlElement = frame
        .query(".murmure-channel-header .murmure-call-camera")
        .expect("the camera button is in the header")
        .dyn_into()
        .unwrap();
    assert_eq!(button.tag_name(), "BUTTON");
    button.focus().unwrap();
    assert_eq!(
        frame.inner.active_element().as_ref(),
        Some(button.unchecked_ref::<web_sys::Element>()),
        "the camera button takes the focus"
    );
    let read = |attribute: &str| button.get_attribute(attribute).unwrap_or_default();
    assert_eq!(read("aria-label"), "Turn the camera on");
    assert_eq!(read("aria-pressed"), "false");
    camera.set(Camera::On);
    leptos::task::tick().await;
    assert_eq!(read("aria-label"), "Turn the camera off");
    assert_eq!(read("aria-pressed"), "true");

    camera.set(Camera::Refused(CameraRefusal::Blocked));
    leptos::task::tick().await;
    let refusal = frame
        .query(".murmure-channel-header .murmure-call-camera-refusal")
        .expect("the refusal of the camera shows");
    assert_eq!(refusal.get_attribute("role").as_deref(), Some("alert"));
    assert_eq!(
        refusal.text_content().as_deref(),
        Some(CameraRefusal::Blocked.notice())
    );
    assert_eq!(read("aria-pressed"), "false");
    assert!(
        frame.query(".murmure-call-mute").is_some(),
        "the call goes on"
    );
    camera.set(Camera::Off);
    phase.set(CallPhase::Idle);
}

/// `MURMURE-813`: in a call, the header groups the controls of the call on one pill. The pill
/// holds the time since the call started, mute, the camera, the share and the fill. The people
/// follow with their count, the member counted, then `Leave` on the ground of an error. Out of
/// a call the header shows no pill.
#[wasm_bindgen_test]
async fn the_header_groups_the_call_on_one_pill() {
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    let pane = channel();
    let shown = pane.shown_channel().unwrap();
    let frame = Frame::new(1025, pane).await;
    let phase = crate::call::phase();
    let participants = crate::call_volumes::participants();
    assert!(
        frame.query(".murmure-call-pill").is_none(),
        "no pill out of a call"
    );
    let started =
        crate::host::now().before(ambre_core::TimeSpan::<ambre_core::FracMs>::new(65_000.0));
    crate::call::where_from().set(Some((shown, started)));
    phase.set(CallPhase::InCall(Microphone::Live));
    participants.set((0..4).map(|_| Id::<User>::mint()).collect());
    leptos::task::tick().await;
    let pill = frame
        .query(".murmure-channel-header .murmure-call-pill")
        .expect("the pill is in the header");
    assert_eq!(pill.get_attribute("role").as_deref(), Some("group"));
    let children = pill.children();
    let classes: Vec<String> = (0..children.length())
        .filter_map(|i| children.item(i))
        .map(|c| c.class_name())
        .collect();
    let order = [
        "murmure-call-clock",
        "murmure-call-mute",
        "murmure-call-camera",
        "murmure-call-share",
        "murmure-call-fill",
        "murmure-call-roster",
        "murmure-call-leave",
    ];
    let mut at = 0;
    for class in order {
        let found = classes[at..]
            .iter()
            .position(|c| c.split_whitespace().any(|w| w == class))
            .unwrap_or_else(|| panic!("{class} after the one before: {classes:?}"));
        at += found + 1;
    }
    let clock = frame.texts(".murmure-call-pill .murmure-call-clock");
    assert_eq!(clock, ["01:05"], "the time since the call started");
    assert_eq!(frame.texts(".murmure-call-pill .murmure-call-count"), ["5"]);
    let leave = frame
        .query(".murmure-call-pill .murmure-call-leave")
        .expect("the leave button");
    assert_eq!(
        leave.get_attribute("aria-label").as_deref(),
        Some("Hang up")
    );
    assert_eq!(frame.texts(".murmure-call-leave-word"), ["Leave"]);
    let ground = web_sys::window()
        .unwrap()
        .get_computed_style(&leave)
        .unwrap()
        .unwrap()
        .get_property_value("background-color")
        .unwrap();
    assert_ne!(ground, "rgba(0, 0, 0, 0)", "Leave stands on a ground");
    participants.set(Vec::new());
    crate::call::where_from().set(None);
    phase.set(CallPhase::Idle);
}

/// `MURMURE-835`, `MURMURE-832`: under the phone width, the header of the channel of a call keeps
/// the fill alone of the pill, then the members. A filled call of a phone lays the round call
/// controls at the foot of the region, in place of the controls of the composer. They are mute,
/// the camera, the share, the messages and hang up. The messages button brings back the band, and
/// the controls of the composer with it.
#[wasm_bindgen_test]
async fn a_phone_keeps_the_fill_in_its_header_and_the_round_controls_at_its_foot() {
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    use ambre_murmure::ui::call_videos::{Fill, Layout, Width};
    let pane = channel();
    let shown = pane.shown_channel().unwrap();
    let frame = Frame::new(390, pane).await;
    let phase = crate::call::phase();
    crate::call::where_from().set(Some((shown, crate::host::now())));
    phase.set(CallPhase::InCall(Microphone::Live));
    leptos::task::tick().await;
    for gone in [
        ".murmure-call-pill .murmure-call-clock",
        ".murmure-call-pill .murmure-call-mute",
        ".murmure-call-pill .murmure-call-camera",
        ".murmure-call-pill .murmure-call-share",
        ".murmure-call-pill .murmure-call-roster",
        ".murmure-call-pill .murmure-call-leave",
        ".murmure-channel-header .murmure-call-devices",
    ] {
        assert_eq!(frame.style_of(gone, "display"), "none", "{gone}");
    }
    for kept in [
        ".murmure-back",
        ".murmure-channel-name",
        ".murmure-call-pill .murmure-call-fill",
    ] {
        assert_ne!(frame.style_of(kept, "display"), "none", "{kept}");
    }
    assert_eq!(
        frame.style_of(".murmure-call-pill", "background-color"),
        "rgba(0, 0, 0, 0)",
        "the fill stands on no pill"
    );
    // The band keeps the composer and shows no round controls.
    let shape = crate::call_stage::shape();
    shape.set((Layout::Band, Width::Phone));
    leptos::task::tick().await;
    assert!(frame.query(".murmure-call-dock-row").is_none());
    assert_ne!(
        frame.style_of(".murmure-composer-bar[data-region=\"channel\"]", "display"),
        "none"
    );
    // A filled call of a phone takes the place of the composer.
    shape.set((Layout::Grid, Width::Phone));
    leptos::task::tick().await;
    let row = frame
        .query(".murmure-call-dock-row")
        .expect("the round controls");
    assert_eq!(row.get_attribute("role").as_deref(), Some("group"));
    let children = row.children();
    let classes: Vec<String> = (0..children.length())
        .filter_map(|i| children.item(i))
        .map(|c| c.class_name())
        .collect();
    let order = [
        "murmure-call-mute",
        "murmure-call-camera",
        "murmure-call-share",
        "murmure-call-messages",
        "murmure-call-hang-up",
    ];
    assert_eq!(classes.len(), order.len(), "{classes:?}");
    for (class, want) in classes.iter().zip(order) {
        assert!(
            class.split_whitespace().any(|w| w == want),
            "{want} in {classes:?}"
        );
    }
    assert_eq!(
        frame.style_of(".murmure-call-dock-row .murmure-call-mute", "width"),
        "52px"
    );
    assert_eq!(
        frame.style_of(
            ".murmure-call-dock-row .murmure-call-hang-up",
            "background-color"
        ),
        frame.token("--error")
    );
    assert_eq!(
        frame.style_of(".murmure-composer-bar[data-region=\"channel\"]", "display"),
        "none",
        "the round controls take the place of the composer"
    );
    // The messages button brings back the band.
    crate::call_stage::fill().set(Fill::Region);
    leptos::task::tick().await;
    frame
        .query(".murmure-call-dock-row .murmure-call-messages")
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    leptos::task::tick().await;
    assert_eq!(crate::call_stage::fill().get_untracked(), Fill::Band);
    // A wider page lays no round controls.
    shape.set((Layout::Grid, Width::Wider));
    leptos::task::tick().await;
    assert!(frame.query(".murmure-call-dock-row").is_none());
    shape.set((Layout::Band, Width::Wider));
    crate::call_stage::fill().set(Fill::Band);
    crate::call::where_from().set(None);
    phase.set(CallPhase::Idle);
}

/// The participants button of a call (`MURMURE-668`, `MURMURE-669`). A call offers
/// it in the header. It is a button with an accessible name that takes the focus, and reports
/// whether its list is open. The list names the member and each other participant. Each other
/// participant carries a pin button with an accessible name and its pressed state, which pins
/// it and unpins it.
#[wasm_bindgen_test]
async fn the_participants_button_names_itself_and_lists_each_participant() {
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    let frame = Frame::new(1025, channel()).await;
    let phase = crate::call::phase();
    let (participants, roster) = (
        crate::call_volumes::participants(),
        crate::call_stage::roster(),
    );
    assert!(
        frame.query(".murmure-call-roster").is_none(),
        "no participants button out of a call"
    );
    phase.set(CallPhase::InCall(Microphone::Live));
    participants.set(vec![Id::<User>::mint(), Id::<User>::mint()]);
    leptos::task::tick().await;
    let button: web_sys::HtmlElement = frame
        .query(".murmure-channel-header .murmure-call-roster")
        .expect("the participants button is in the header")
        .dyn_into()
        .unwrap();
    assert_eq!(button.tag_name(), "BUTTON");
    button.focus().unwrap();
    assert_eq!(
        frame.inner.active_element().as_ref(),
        Some(button.unchecked_ref::<web_sys::Element>()),
        "the participants button takes the focus"
    );
    let read = |attribute: &str| button.get_attribute(attribute).unwrap_or_default();
    assert_eq!(read("aria-label"), "Participants");
    assert_eq!(read("aria-expanded"), "false");
    assert!(frame.query(".murmure-call-roster-list").is_none());
    button.click();
    leptos::task::tick().await;
    assert_eq!(read("aria-expanded"), "true");
    assert_eq!(
        frame.texts(".murmure-call-roster-list .murmure-call-roster-name"),
        ["You", "A participant", "A participant"]
    );
    button.click();
    leptos::task::tick().await;
    assert!(frame.query(".murmure-call-roster-list").is_none());
    // Each other participant carries a pin button, which pins it and a second press unpins.
    button.click();
    leptos::task::tick().await;
    let pins = frame
        .inner
        .query_selector_all(".murmure-call-roster-list .murmure-call-pin")
        .unwrap();
    assert_eq!(pins.length(), 2, "one pin button per other participant");
    let pin: web_sys::HtmlElement = pins.get(0).unwrap().dyn_into().unwrap();
    assert_eq!(pin.tag_name(), "BUTTON");
    pin.focus().unwrap();
    assert_eq!(
        frame.inner.active_element().as_ref(),
        Some(pin.unchecked_ref::<web_sys::Element>()),
        "a pin button takes the focus"
    );
    let pin_read = |attribute: &str| pin.get_attribute(attribute).unwrap_or_default();
    // The pin is titled by its command, and its list item names the participant.
    assert_eq!(pin_read("aria-label"), "Pin");
    assert_eq!(pin_read("aria-pressed"), "false");
    let first = participants.get_untracked()[0];
    pin.click();
    leptos::task::tick().await;
    assert_eq!(crate::call_stage::pinned().get_untracked(), Some(first));
    let pin: web_sys::HtmlElement = frame
        .query(".murmure-call-roster-list .murmure-call-pin")
        .unwrap()
        .dyn_into()
        .unwrap();
    assert_eq!(pin.get_attribute("aria-label").unwrap_or_default(), "Unpin");
    assert_eq!(
        pin.get_attribute("aria-pressed").unwrap_or_default(),
        "true"
    );
    pin.click();
    leptos::task::tick().await;
    assert_eq!(crate::call_stage::pinned().get_untracked(), None);
    roster.set(ambre_chrome::Openness::Closed);
    participants.set(Vec::new());
    phase.set(CallPhase::Idle);
}

/// The page buttons of a call (`MURMURE-669`, `MURMURE-654`). A band of one page offers none.
/// Past five other participants, the header offers the two, each a button with an accessible
/// name that takes the focus. Each is disabled at the end it turns to, and a press turns the
/// page.
#[wasm_bindgen_test]
async fn the_page_buttons_name_themselves_and_turn_the_page() {
    use ambre_core::index::Pos;
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    use ambre_murmure::ui::call_videos::GridPages;
    let frame = Frame::new(1025, channel()).await;
    let (phase, participants) = (crate::call::phase(), crate::call_volumes::participants());
    let page = crate::call_stage::page();
    phase.set(CallPhase::InCall(Microphone::Live));
    participants.set((0..5).map(|_| Id::<User>::mint()).collect());
    leptos::task::tick().await;
    assert!(
        frame.query(".murmure-call-page-next").is_none(),
        "five participants take one page of the band"
    );
    participants.set((0..12).map(|_| Id::<User>::mint()).collect());
    leptos::task::tick().await;
    let named = |selector: &str| -> web_sys::HtmlButtonElement {
        frame
            .query(&format!(".murmure-channel-header {selector}"))
            .expect("a page button in the header")
            .dyn_into()
            .unwrap()
    };
    let (previous, next) = (
        named(".murmure-call-page-previous"),
        named(".murmure-call-page-next"),
    );
    assert_eq!(
        next.get_attribute("aria-label").unwrap_or_default(),
        "Next page of the call"
    );
    assert_eq!(
        previous.get_attribute("aria-label").unwrap_or_default(),
        "Previous page of the call"
    );
    assert!(previous.disabled(), "no page before the first");
    next.focus().unwrap();
    assert_eq!(
        frame.inner.active_element().as_ref(),
        Some(next.unchecked_ref::<web_sys::Element>()),
        "a page button takes the focus"
    );
    next.click();
    leptos::task::tick().await;
    assert_eq!(page.get_untracked(), Pos::<GridPages>::new(1));
    assert!(!previous.disabled());
    assert_eq!(frame.texts(".murmure-call-page-number"), ["2 / 3"]);
    next.click();
    leptos::task::tick().await;
    assert!(next.disabled(), "no page after the last");
    previous.click();
    previous.click();
    leptos::task::tick().await;
    assert_eq!(page.get_untracked(), Pos::<GridPages>::new(0));
    participants.set(Vec::new());
    phase.set(CallPhase::Idle);
}

/// The fill button of a call (`MURMURE-659`, `MURMURE-657`). A call offers it in the header. It
/// is a button with an accessible name that takes the focus and carries its pressed state, and
/// the keyboard presses it. A press widens the call, and a second brings back the band.
#[wasm_bindgen_test]
async fn the_fill_button_names_itself_and_widens_the_call() {
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    use ambre_murmure::ui::call_videos::Fill;
    let frame = Frame::new(1025, channel()).await;
    let (phase, fill) = (crate::call::phase(), crate::call_stage::fill());
    assert!(
        frame.query(".murmure-call-fill").is_none(),
        "no fill button out of a call"
    );
    phase.set(CallPhase::InCall(Microphone::Live));
    leptos::task::tick().await;
    let button: web_sys::HtmlElement = frame
        .query(".murmure-channel-header .murmure-call-fill")
        .expect("the fill button is in the header")
        .dyn_into()
        .unwrap();
    assert_eq!(button.tag_name(), "BUTTON");
    button.focus().unwrap();
    assert_eq!(
        frame.inner.active_element().as_ref(),
        Some(button.unchecked_ref::<web_sys::Element>()),
        "the fill button takes the focus"
    );
    let read = |attribute: &str| button.get_attribute(attribute).unwrap_or_default();
    assert_eq!(read("aria-label"), "Fill the channel region with the call");
    assert_eq!(read("aria-pressed"), "false");
    // A native button: Enter and Space press it, as a click does.
    button.click();
    leptos::task::tick().await;
    assert_eq!(fill.get_untracked(), Fill::Region);
    assert_eq!(read("aria-label"), "Shrink the call to a band");
    assert_eq!(read("aria-pressed"), "true");
    button.click();
    leptos::task::tick().await;
    assert_eq!(fill.get_untracked(), Fill::Band);
    assert_eq!(read("aria-pressed"), "false");
    phase.set(CallPhase::Idle);
}

/// The share button of the header (`MURMURE-633`, `MURMURE-634`, `MURMURE-630`). It is a button
/// with an accessible name that takes the focus and carries its pressed state. A refusal is an
/// alert that says why, and a take-over is a status that says another member shares. Mute and
/// hang up stay through both.
#[wasm_bindgen_test]
async fn the_share_button_names_itself_and_carries_its_pressed_state() {
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone, Share, ShareRefusal};
    let frame = Frame::new(1025, channel()).await;
    let (phase, share) = (crate::call::phase(), crate::call::share());
    assert!(
        frame.query(".murmure-call-share").is_none(),
        "no share button out of a call"
    );
    phase.set(CallPhase::InCall(Microphone::Live));
    leptos::task::tick().await;
    let button: web_sys::HtmlElement = frame
        .query(".murmure-channel-header .murmure-call-share")
        .expect("the share button is in the header")
        .dyn_into()
        .unwrap();
    assert_eq!(button.tag_name(), "BUTTON");
    button.focus().unwrap();
    assert_eq!(
        frame.inner.active_element().as_ref(),
        Some(button.unchecked_ref::<web_sys::Element>()),
        "the share button takes the focus"
    );
    let read = |attribute: &str| button.get_attribute(attribute).unwrap_or_default();
    assert_eq!(read("aria-label"), "Share the screen");
    assert_eq!(read("aria-pressed"), "false");
    share.set(Share::On);
    leptos::task::tick().await;
    assert_eq!(read("aria-label"), "Stop sharing the screen");
    assert_eq!(read("aria-pressed"), "true");
    assert!(frame.query(".murmure-call-share-notice").is_none());

    share.set(Share::Refused(ShareRefusal::Refused));
    leptos::task::tick().await;
    let notice = frame
        .query(".murmure-channel-header .murmure-call-share-notice")
        .expect("the refusal of the screen shows");
    assert_eq!(notice.get_attribute("role").as_deref(), Some("alert"));
    assert_eq!(
        notice.text_content().as_deref(),
        Some(ShareRefusal::Refused.notice())
    );
    assert_eq!(read("aria-pressed"), "false");

    share.set(Share::TakenOver);
    leptos::task::tick().await;
    let notice = frame
        .query(".murmure-channel-header .murmure-call-share-notice")
        .expect("the take-over shows");
    assert_eq!(notice.get_attribute("role").as_deref(), Some("status"));
    assert_eq!(
        notice.text_content().as_deref(),
        Some("Another member shares the screen now")
    );
    assert!(
        frame.query(".murmure-call-mute").is_some()
            && frame.query(".murmure-call-hang-up").is_some(),
        "the call goes on"
    );
    share.set(Share::Off);
    phase.set(CallPhase::Idle);
}

/// The device panel of a call (`MURMURE-611`, `MURMURE-845`). Out of a call the header offers no
/// devices control. During a call a chevron sits beside mute and another beside the camera. Each
/// is a button with an accessible name that takes the focus, and reads whether the panel is open.
/// Each choice of the panel is a select that its visible label names, and it takes the focus.
#[wasm_bindgen_test]
async fn the_device_controls_name_themselves_and_take_the_focus() {
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    let pane = channel();
    let shown = pane.shown_channel().unwrap();
    let frame = Frame::new(1025, pane).await;
    assert!(
        frame
            .query(".murmure-channel-header .murmure-call-devices")
            .is_none(),
        "out of a call, Settings holds the devices"
    );
    let phase = crate::call::phase();
    crate::call::where_from().set(Some((shown, crate::host::now())));
    phase.set(CallPhase::InCall(Microphone::Live));
    leptos::task::tick().await;
    let order: Vec<String> = frame
        .inner
        .query_selector_all(".murmure-call-pill .ambre-icon-button")
        .unwrap()
        .values()
        .into_iter()
        .filter_map(|n| n.ok()?.dyn_into::<web_sys::Element>().ok())
        .map(|el| el.class_name())
        .take(4)
        .collect();
    assert!(order[0].contains("murmure-call-mute"), "{order:?}");
    assert!(
        order[1].contains("murmure-call-devices-microphone"),
        "{order:?}"
    );
    assert!(order[2].contains("murmure-call-camera"), "{order:?}");
    assert!(
        order[3].contains("murmure-call-devices-camera"),
        "{order:?}"
    );
    for chevron in [
        ".murmure-call-devices-microphone",
        ".murmure-call-devices-camera",
    ] {
        let button: web_sys::HtmlElement = frame
            .query(&format!(".murmure-channel-header {chevron}"))
            .expect("the chevron is in the pill")
            .dyn_into()
            .unwrap();
        assert_eq!(button.tag_name(), "BUTTON");
        assert_eq!(
            button.get_attribute("aria-label").as_deref(),
            Some("Call devices")
        );
        assert_eq!(
            button.get_attribute("aria-expanded").as_deref(),
            Some("false")
        );
        button.focus().unwrap();
        assert_eq!(
            frame.inner.active_element().as_ref(),
            Some(button.unchecked_ref::<web_sys::Element>())
        );
        frame.click(chevron).await;
        assert_eq!(
            button.get_attribute("aria-expanded").as_deref(),
            Some("true")
        );
        let select: web_sys::HtmlElement = frame
            .query(".murmure-call-panel .murmure-call-microphone .ambre-select-trigger")
            .expect("the choice of microphone shows")
            .dyn_into()
            .unwrap();
        assert_eq!(
            select.get_attribute("aria-label").as_deref(),
            Some("Microphone")
        );
        select.focus().unwrap();
        assert_eq!(
            frame.inner.active_element().as_ref(),
            Some(select.unchecked_ref::<web_sys::Element>())
        );
        frame.click(chevron).await;
        assert!(frame.query(".murmure-call-panel").is_none());
    }
    crate::call::where_from().set(None);
    phase.set(CallPhase::Idle);
}

/// The channel each command opens, `None` for any other command.
fn opened(commands: &[LogicCommand]) -> Vec<Option<Id<Channel>>> {
    commands
        .iter()
        .map(|c| match c {
            LogicCommand::OpenChannel { channel_id } => Some(*channel_id),
            _ => None,
        })
        .collect()
}

/// The sidebar draws the joined public channels of the space by category,
/// then the private channels and the direct messages. The
/// channel to join is in a section apart (`MURMURE-164`).
#[wasm_bindgen_test]
async fn the_sidebar_draws_its_sections_in_order() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    assert_eq!(
        frame.texts(".murmure-section-title"),
        ["Acme", "Team", "Private", "Direct messages", "To join"]
    );
    assert_eq!(
        frame.texts(".murmure-entry-name"),
        [
            "general",
            "sales",
            "Private channel",
            "Direct message",
            "random"
        ],
        "a private channel or a direct message the relay names nothing for"
    );
    let groups = frame.inner.query_selector_all(".murmure-section").unwrap();
    let last = groups.item(groups.length() - 1).unwrap();
    let last: web_sys::Element = last.dyn_into().unwrap();
    assert_eq!(last.get_attribute("data-group").as_deref(), Some("to-join"));
}

/// A private channel and a named direct message show their names before
/// either opens, as the relay's listing carried them (`MURMURE-490`).
#[wasm_bindgen_test]
async fn a_named_channel_not_open_shows_its_name() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let mut listing = acme.members(&[]);
    if let UiEvent::MemberChannels { names, .. } = &mut listing {
        let named = |channel_id, name: &str| ChannelName {
            channel_id,
            name: ambre_core::Validated::<ambre_core::Name>::parse(name).unwrap(),
            category: None,
        };
        *names = vec![named(acme.board, "board"), named(acme.direct, "trip")];
    }
    assert!(frame.absorb(listing).await.is_empty());
    assert_eq!(
        frame.texts(".murmure-entry-name"),
        ["general", "sales", "board", "trip", "random"]
    );
}

/// A direct message nobody named shows its other members, closed and once
/// open, and the header names it the same way (`MURMURE-492`).
#[wasm_bindgen_test]
async fn an_unnamed_direct_message_shows_its_other_members() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let mut listing = acme.members(&[]);
    if let UiEvent::MemberChannels { peers, .. } = &mut listing {
        *peers = vec![DirectPeers {
            channel_id: acme.direct,
            names: vec![
                ambre_core::Validated::<ambre_core::DisplayName>::parse("Bob").unwrap(),
                ambre_core::Validated::<ambre_core::DisplayName>::parse("Carol").unwrap(),
            ],
            left: Vec::new(),
        }];
    }
    assert!(frame.absorb(listing).await.is_empty());
    assert_eq!(
        frame.texts(".murmure-entry-name"),
        [
            "general",
            "sales",
            "Private channel",
            "Bob, Carol",
            "random"
        ]
    );
    frame.select("Bob, Carol").await;
    assert_eq!(frame.texts(".murmure-channel-name"), ["Bob, Carol"]);
}

/// A channel with activity shows the relay's mark before any count, then
/// its counts once known, and a read channel shows nothing (`MURMURE-119`,
/// `MURMURE-165`).
#[wasm_bindgen_test]
async fn a_channel_shows_its_mark_then_its_counts() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let badges = |frame: &Frame| {
        let entry = frame.entry("sales");
        let mark = entry.query_selector(".murmure-mark").unwrap().is_some();
        let text = |selector| {
            entry
                .query_selector(selector)
                .unwrap()
                .and_then(|el| el.text_content())
        };
        (mark, text(".murmure-count"), text(".murmure-mention-badge"))
    };
    assert_eq!(badges(&frame), (false, None, None));

    frame
        .absorb(activity(acme.sales, ambre_bus::Activity::Active, None))
        .await;
    assert_eq!(badges(&frame), (true, None, None), "the mark, no count yet");

    frame
        .absorb(activity(
            acme.sales,
            ambre_bus::Activity::Active,
            Some((3, 1)),
        ))
        .await;
    assert_eq!(
        badges(&frame),
        (false, Some("2".to_owned()), Some("1".to_owned()))
    );

    frame
        .absorb(activity(acme.general, ambre_bus::Activity::Active, None))
        .await;
    assert_eq!(
        badges(&frame),
        (false, Some("2".to_owned()), Some("1".to_owned())),
        "a channel absent from an answer keeps its counts"
    );

    frame
        .absorb(activity(
            acme.sales,
            ambre_bus::Activity::Quiet,
            Some((0, 0)),
        ))
        .await;
    assert_eq!(
        badges(&frame),
        (false, None, None),
        "read, it shows nothing"
    );
}

/// Selecting a channel shows it in the content and marks it current. It
/// opens the first time only, and nothing is sent for the channel left
/// behind, so its read cursor stays (`MURMURE-167`).
#[wasm_bindgen_test]
async fn selecting_a_channel_sends_nothing_for_the_one_left_behind() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let current =
        |frame: &Frame| frame.texts(".murmure-entry[aria-current=\"page\"] .murmure-entry-name");

    frame.select("general").await;
    assert_eq!(
        frame.pane.get_untracked(),
        MurmurePane::channel(acme.general)
    );
    assert_eq!(current(&frame), ["general"]);
    assert_eq!(frame.texts(".murmure-channel-name"), ["general"]);

    frame.select("sales").await;
    assert_eq!(current(&frame), ["sales"]);
    frame.select("general").await;
    assert_eq!(
        opened(&frame.sent.get_untracked()),
        [Some(acme.general), Some(acme.sales)],
        "each channel opens once, and nothing else is sent"
    );
}

/// Selecting a channel to join joins it in its space. The join shows the
/// channel, opens it, and lists the channels again, so it moves among the
/// joined ones.
#[wasm_bindgen_test]
async fn a_channel_to_join_is_joined_then_shown() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.select("random").await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent[..],
            [LogicCommand::Space {
                space_id,
                command: SpaceCommand::JoinChannel { channel_id },
            }] if space_id == acme.space && channel_id == acme.random
        ),
        "{sent:?}"
    );
    assert_eq!(frame.pane.get_untracked(), MurmurePane::ChannelList);

    let joined = UiEvent::Space {
        space_id: acme.space,
        event: SpaceEvent::Joined {
            channel_id: acme.random,
        },
    };
    let answer = frame.absorb(joined).await;
    assert!(matches!(answer[0], LogicCommand::ListMemberChannels));
    assert_eq!(opened(&answer[1..]), [Some(acme.random)]);
    assert_eq!(
        frame.pane.get_untracked(),
        MurmurePane::channel(acme.random)
    );

    assert!(frame.absorb(acme.members(&[acme.random])).await.is_empty());
    assert!(
        !frame
            .texts(".murmure-section-title")
            .contains(&"To join".to_owned()),
        "nothing is left to join"
    );
}

/// A space the user joined no channel of opens for its catalogue, and its
/// channels show to join (`MURMURE-486`). The empty private group offers its
/// `+` over them (`MURMURE-972`).
#[wasm_bindgen_test]
async fn a_space_with_no_channel_of_the_user_shows_its_channels_to_join() {
    let acme = Acme::new();
    let frame = Frame::with(1025, MurmureRelay::new()).await;
    let alone = UiEvent::MemberChannels {
        channels: Vec::new(),
        spaces: vec![acme.space],
        names: Vec::new(),
        peers: Vec::new(),
    };
    let opened = frame.absorb(alone.clone()).await;
    assert!(
        matches!(opened[..], [LogicCommand::OpenSpace { space_id }] if space_id == acme.space),
        "{opened:?}"
    );
    assert!(frame.absorb(acme.catalogue()).await.is_empty());
    assert_eq!(
        frame.texts(".murmure-section-title"),
        ["Private", "To join"]
    );
    let mut names = frame.texts(".murmure-entry-name");
    names.sort();
    assert_eq!(names, ["general", "random", "sales"]);
    assert!(frame.absorb(alone).await.is_empty(), "it opens once");
}

/// A public channel the user left moves among those to join, and a pane
/// showing it goes back to the channel list.
#[wasm_bindgen_test]
async fn a_channel_left_leaves_the_sidebar_and_the_pane() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.select("sales").await;
    let left = UiEvent::Space {
        space_id: acme.space,
        event: SpaceEvent::ChannelLeft {
            channel_id: acme.sales,
        },
    };
    assert!(frame.absorb(left).await.is_empty());
    assert_eq!(frame.pane.get_untracked(), MurmurePane::ChannelList);
    assert_eq!(
        frame.texts(".murmure-section[data-group=\"to-join\"] .murmure-entry-name"),
        ["sales", "random"]
    );
}

/// A space the user lost leaves the sidebar with every channel of it, and a
/// pane showing one goes back to the channel list. A later invite shows it
/// again (`MURMURE-488`).
#[wasm_bindgen_test]
async fn a_space_lost_leaves_the_sidebar_with_its_channels() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.select("sales").await;
    let lost = UiEvent::Space {
        space_id: acme.space,
        event: SpaceEvent::Left,
    };
    assert!(frame.absorb(lost).await.is_empty());
    assert_eq!(frame.pane.get_untracked(), MurmurePane::ChannelList);
    assert_eq!(frame.texts(".murmure-section-title"), ["Direct messages"]);

    let again = frame.absorb(acme.members(&[])).await;
    assert!(
        matches!(again[..], [LogicCommand::OpenSpace { space_id }] if space_id == acme.space),
        "{again:?}"
    );
    assert!(frame.absorb(acme.catalogue()).await.is_empty());
    frame.select("sales").await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent[..],
            [LogicCommand::OpenChannel { channel_id: a }, LogicCommand::OpenChannel { channel_id: b }]
                if a == acme.sales && b == acme.sales
        ),
        "the channel opens again: {sent:?}"
    );
}

/// Alice online and Bob offline, as the Logic thread lists the members of
/// the space.
fn alice_and_bob(acme: &Acme) -> (Id<User>, UiEvent) {
    let alice = Id::<User>::mint();
    let member = |user_id, name: &str, presence| MemberView {
        user_id,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse(name).unwrap(),
        presence,
    };
    let event = UiEvent::Space {
        space_id: acme.space,
        event: SpaceEvent::Members {
            members: vec![
                member(alice, "Alice Martin", Presence::Online),
                member(Id::<User>::mint(), "Bob", Presence::Offline),
            ],
        },
    };
    (alice, event)
}

impl Frame {
    /// The computed value of `property` on the element `selector` names.
    fn style_of(&self, selector: &str, property: &str) -> String {
        let el = self
            .query(selector)
            .unwrap_or_else(|| panic!("{selector} is on screen"));
        self.frame
            .content_window()
            .unwrap()
            .get_computed_style(&el)
            .unwrap()
            .unwrap()
            .get_property_value(property)
            .unwrap()
    }

    async fn filter(&self, text: &str) {
        self.type_into(".murmure-members-filter", text).await;
    }

    /// Type `text` into the field `selector` names, as one input event.
    async fn type_into(&self, selector: &str, text: &str) {
        let input: web_sys::HtmlInputElement = self
            .query(selector)
            .unwrap_or_else(|| panic!("{selector} is on screen"))
            .dyn_into()
            .unwrap();
        input.set_value(text);
        input
            .dispatch_event(&web_sys::Event::new("input").unwrap())
            .unwrap();
        leptos::task::tick().await;
    }
}

/// The header of a channel in a space opens the member list of the space
/// in the panel. Each member shows by name and initials on their identity
/// colour (`MURMURE-441`, `PROFILE-002`), with a mark for their presence
/// (`MURMURE-442`). The filter narrows the list and sends nothing.
#[wasm_bindgen_test]
async fn the_member_list_shows_each_member_by_name_initials_and_presence() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let (alice, members) = alice_and_bob(&acme);
    assert!(frame.absorb(members).await.is_empty());
    frame.select("sales").await;
    assert!(frame.query(".murmure-members").is_none(), "closed at first");
    frame.space_members().await;
    assert_eq!(
        frame.pane.get_untracked(),
        MurmurePane::Members {
            channel: acme.sales
        }
    );
    assert!(
        frame.regions().await.panel > 0.0,
        "the panel holds the list"
    );
    let panel = frame.query(".ambre-panel").unwrap();
    assert_eq!(
        panel.get_attribute("aria-label").as_deref(),
        Some("Members")
    );

    assert_eq!(frame.texts(".murmure-member-name"), ["Alice Martin", "Bob"]);
    assert_eq!(frame.texts(".murmure-member .ambre-avatar"), ["AM", "BO"]);
    let avatar = frame.query(".murmure-member .ambre-avatar").unwrap();
    assert_eq!(
        avatar.get_attribute("title").as_deref(),
        Some("Alice Martin")
    );
    let [r, g, b, _] = ambre_draw::peer_color(&alice).to_rgba8().to_u8_array();
    assert_eq!(
        frame.style_of(".murmure-member .ambre-avatar", "background-color"),
        format!("rgb({r}, {g}, {b})"),
        "the avatar takes the identity colour"
    );
    let marks = frame.inner.query_selector_all(".murmure-presence").unwrap();
    let mark = |i| -> (Option<String>, Option<String>) {
        let el: web_sys::Element = marks.item(i).unwrap().dyn_into().unwrap();
        (
            el.get_attribute("data-presence"),
            el.get_attribute("aria-label"),
        )
    };
    assert_eq!(mark(0), (Some("online".into()), Some("Online".into())));
    assert_eq!(mark(1), (Some("offline".into()), Some("Offline".into())));

    let sent = frame.sent.get_untracked().len();
    frame.filter("bo").await;
    assert_eq!(frame.texts(".murmure-member-name"), ["Bob"]);
    frame.filter("").await;
    assert_eq!(frame.texts(".murmure-member-name").len(), 2);
    assert_eq!(
        frame.sent.get_untracked().len(),
        sent,
        "the filter sends nothing"
    );

    frame.click(".murmure-members-toggle").await;
    assert_eq!(frame.pane.get_untracked(), MurmurePane::channel(acme.sales));
    assert_eq!(frame.regions().await.panel, 0.0, "the list closes");
}

/// Another member's row writes to them: a click fetches their key for the
/// check of the pin (the Murmure members spec). The user's own row is no
/// button.
#[wasm_bindgen_test]
async fn a_click_on_another_member_fetches_their_key() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let (alice, members) = alice_and_bob(&acme);
    let session = UiEvent::Rest {
        id: Some(ambre_bus::next_request()),
        evt: ambre_bus::RestEvent::SessionReady {
            user_id: alice,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Alice Martin")
                .unwrap(),
            email: ambre_core::Email::from("alice@test.local"),
        },
    };
    assert!(frame.absorb(session).await.is_empty());
    assert!(frame.absorb(members).await.is_empty());
    frame.select("sales").await;
    frame.space_members().await;
    assert_eq!(
        frame.texts(".murmure-member-open .murmure-member-name"),
        ["Bob"]
    );

    frame.click(".murmure-member-open").await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent.last(),
            Some(LogicCommand::Rest { cmd: ambre_bus::RestCommand::FetchMemberKey { user_id }, .. })
                if *user_id != alice
        ),
        "{sent:?}"
    );
}

/// A private channel shows an invite control, and a public one none. Its
/// list offers the other members of the space, and its filter sends nothing.
/// A choice fetches the key for the check of the pin, then closes the list.
#[wasm_bindgen_test]
async fn the_invite_control_offers_the_other_members_and_fetches_a_key() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let (alice, members) = alice_and_bob(&acme);
    let session = UiEvent::Rest {
        id: Some(ambre_bus::next_request()),
        evt: ambre_bus::RestEvent::SessionReady {
            user_id: alice,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Alice Martin")
                .unwrap(),
            email: ambre_core::Email::from("alice@test.local"),
        },
    };
    assert!(frame.absorb(session).await.is_empty());
    assert!(frame.absorb(members).await.is_empty());
    frame.select("general").await;
    assert!(frame.query(".murmure-invite-toggle").is_none());

    frame.select("Private channel").await;
    assert!(frame.query(".murmure-invite-picker").is_none(), "closed");
    frame.click(".murmure-invite-toggle").await;
    let names = ".murmure-invite-picker .murmure-member-name";
    assert_eq!(frame.texts(names), ["Bob"]);
    let sent = frame.sent.get_untracked().len();
    frame.type_into(".murmure-invite-filter", "zz").await;
    assert!(frame.texts(names).is_empty());
    frame.type_into(".murmure-invite-filter", "").await;
    assert_eq!(
        frame.sent.get_untracked().len(),
        sent,
        "the filter sends nothing"
    );

    frame
        .click(".murmure-invite-picker .murmure-member-open")
        .await;
    let sent = frame.sent.get_untracked();
    let Some(LogicCommand::Rest {
        cmd: ambre_bus::RestCommand::FetchMemberKey { user_id: bob },
        ..
    }) = sent.last().cloned()
    else {
        panic!("no key fetched: {sent:?}");
    };
    assert_ne!(bob, alice);
    assert!(frame.query(".murmure-invite-picker").is_none(), "it closes");
    assert_eq!(frame.relay.take_invite(bob), Some(acme.board));
}

/// Online is a filled dot and offline a hollow ring: the two marks differ
/// in shape as well as in colour (`MURMURE-443`).
#[wasm_bindgen_test]
async fn the_presence_marks_differ_in_shape_as_well_as_in_colour() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    assert!(frame.absorb(alice_and_bob(&acme).1).await.is_empty());
    frame.select("general").await;
    frame.space_members().await;
    let online = ".murmure-presence[data-presence=\"online\"]";
    let offline = ".murmure-presence[data-presence=\"offline\"]";
    assert_eq!(frame.style_of(online, "border-top-width"), "0px");
    assert_ne!(
        frame.style_of(online, "background-color"),
        "rgba(0, 0, 0, 0)",
        "online is filled"
    );
    assert_eq!(frame.style_of(offline, "border-top-width"), "2px");
    assert_eq!(
        frame.style_of(offline, "background-color"),
        "rgba(0, 0, 0, 0)",
        "offline is hollow"
    );
    assert_ne!(
        frame.style_of(online, "background-color"),
        frame.style_of(offline, "border-top-color"),
        "and the colours differ"
    );
}

/// The list opened from a channel marks who watches that channel, this user
/// included, whatever their mark in the space. Another channel's list marks
/// none of them, and the mark leaves once the member stops watching
/// (`MURMURE-519`).
#[wasm_bindgen_test]
async fn the_member_list_marks_who_watches_the_channel() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let (alice, bob, carol) = (Id::<User>::mint(), Id::<User>::mint(), Id::<User>::mint());
    let member = |user_id, name: &str| MemberView {
        user_id,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse(name).unwrap(),
        presence: Presence::Offline,
    };
    let session = UiEvent::Rest {
        id: Some(ambre_bus::next_request()),
        evt: ambre_bus::RestEvent::SessionReady {
            user_id: alice,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Alice").unwrap(),
            email: ambre_core::Email::from("alice@test.local"),
        },
    };
    assert!(frame.absorb(session).await.is_empty());
    let members = UiEvent::Space {
        space_id: acme.space,
        event: SpaceEvent::Members {
            members: vec![
                member(alice, "Alice"),
                member(bob, "Bob"),
                member(carol, "Carol"),
            ],
        },
    };
    assert!(frame.absorb(members).await.is_empty());
    let watchers = ambre_murmure::ui::testing::watchers;
    let marks = |frame: &Frame| -> Vec<Option<String>> {
        let list = frame.inner.query_selector_all(".murmure-presence").unwrap();
        (0..list.length())
            .map(|i| {
                let el: web_sys::Element = list.item(i).unwrap().dyn_into().unwrap();
                el.get_attribute("data-presence")
            })
            .collect()
    };
    let (here, offline) = (Some("here".to_owned()), Some("offline".to_owned()));

    assert!(
        frame
            .absorb(watchers(acme.sales, vec![bob]))
            .await
            .is_empty()
    );
    frame.select("sales").await;
    frame.space_members().await;
    assert_eq!(
        frame.texts(".murmure-member-name"),
        ["Alice", "Bob", "Carol"]
    );
    assert_eq!(marks(&frame), [here.clone(), here.clone(), offline.clone()]);
    let label = frame
        .query(".murmure-presence[data-presence=\"here\"]")
        .and_then(|el| el.get_attribute("aria-label"));
    assert_eq!(label.as_deref(), Some("In this channel"));

    frame.select("general").await;
    frame.space_members().await;
    assert_eq!(
        marks(&frame),
        [here.clone(), offline.clone(), offline.clone()],
        "the list of another channel marks this user alone"
    );

    frame.select("sales").await;
    frame.space_members().await;
    assert_eq!(marks(&frame), [here.clone(), here.clone(), offline.clone()]);
    assert!(
        frame
            .absorb(watchers(acme.sales, Vec::new()))
            .await
            .is_empty()
    );
    assert_eq!(marks(&frame), [here, offline.clone(), offline]);
}

/// A member in the channel is a dot inside a ring, unlike the filled dot of
/// online and the hollow ring of offline (`MURMURE-520`).
#[wasm_bindgen_test]
async fn the_mark_of_the_channel_differs_in_shape_from_the_others() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let (_, members) = alice_and_bob(&acme);
    let UiEvent::Space {
        event: SpaceEvent::Members { members: rows },
        ..
    } = &members
    else {
        panic!("alice_and_bob lists members")
    };
    let carol = Id::<User>::mint();
    let mut rows = rows.clone();
    rows.push(MemberView {
        user_id: carol,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Carol").unwrap(),
        presence: Presence::Online,
    });
    let members = UiEvent::Space {
        space_id: acme.space,
        event: SpaceEvent::Members { members: rows },
    };
    assert!(frame.absorb(members).await.is_empty());
    let watching = ambre_murmure::ui::testing::watchers(acme.general, vec![carol]);
    assert!(frame.absorb(watching).await.is_empty());
    frame.select("general").await;
    frame.space_members().await;
    let here = ".murmure-presence[data-presence=\"here\"]";
    let online = ".murmure-presence[data-presence=\"online\"]";
    let offline = ".murmure-presence[data-presence=\"offline\"]";
    assert_eq!(frame.style_of(here, "border-top-width"), "2px", "a ring");
    assert_ne!(
        frame.style_of(here, "background-color"),
        "rgba(0, 0, 0, 0)",
        "around a dot"
    );
    assert_ne!(frame.style_of(here, "box-shadow"), "none");
    assert_eq!(frame.style_of(online, "border-top-width"), "0px");
    assert_eq!(
        frame.style_of(offline, "background-color"),
        "rgba(0, 0, 0, 0)"
    );
    assert_ne!(
        frame.style_of(here, "background-color"),
        frame.style_of(online, "background-color"),
        "and its colour is its own"
    );
}

impl Frame {
    /// Opens the member list of the channel shown, on the members of its space.
    async fn space_members(&self) {
        self.click(".murmure-members-toggle").await;
        self.click(".murmure-members [role=\"radio\"]:nth-of-type(2)")
            .await;
    }

    /// The request of the last listing of members the page sent.
    fn listing_asked(&self) -> (Id<Channel>, ambre_core::Seq<ambre_bus::Request>) {
        self.sent
            .get_untracked()
            .iter()
            .rev()
            .find_map(|command| match command {
                LogicCommand::Channel {
                    channel_id,
                    command: ambre_murmure::message::MurmureCommand::ListMembers { id },
                } => Some((*channel_id, *id)),
                _ => None,
            })
            .expect("the panel asks for its members")
    }
}

/// A member of a channel, as its signed log reads.
fn channel_member(
    name: &str,
    role: ambre_bus::Role,
    standing: ambre_bus::MemberStanding,
) -> ambre_bus::MemberInfo {
    ambre_bus::MemberInfo {
        user_id: Id::<User>::mint(),
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse(name).unwrap(),
        email: ambre_core::Email::from("someone@test.local"),
        role,
        standing,
        consent: ambre_bus::Consent::Accepted,
        avatar: None,
    }
}

/// `MURMURE-975`, `MURMURE-976`, `MURMURE-978`: a private channel lists who
/// holds its key, by role. A row nobody signed for stands apart, and the
/// sentence warns in place of its claim.
#[wasm_bindgen_test]
async fn a_private_channel_says_who_reads_it_and_sets_an_unsigned_row_apart() {
    use ambre_bus::{MemberStanding, Role};
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.select("Private channel").await;
    frame.click(".murmure-members-toggle").await;
    assert!(
        frame.query(".murmure-members-claim").is_none(),
        "no answer yet, so no claim"
    );
    let (channel, id) = frame.listing_asked();
    assert_eq!(channel, acme.board);
    let mut members = vec![
        channel_member("Karim", Role::Editor, MemberStanding::Verified),
        channel_member("Lea", Role::Owner, MemberStanding::Verified),
    ];
    let answer = |members: &[ambre_bus::MemberInfo], id| UiEvent::Rest {
        id: Some(id),
        evt: ambre_bus::RestEvent::DocumentMembers {
            document_id: Id::mint(),
            members: members.to_vec(),
        },
    };
    frame.absorb(answer(&members, id)).await;
    assert_eq!(frame.texts(".murmure-member-name"), ["Lea", "Karim"]);
    assert_eq!(frame.texts(".murmure-member-role"), ["Owner", "Editor"]);
    let claim = frame.texts(".murmure-members-claim").concat();
    assert!(
        claim.contains("Only these 2 people hold the key"),
        "{claim}"
    );
    assert!(claim.contains("not even an owner of Acme"), "{claim}");
    assert!(
        frame.query(".murmure-members [role=\"radio\"]").is_none(),
        "one list alone"
    );

    members.push(channel_member(
        "Samia",
        Role::Editor,
        MemberStanding::Unverified,
    ));
    frame
        .absorb(UiEvent::Channel {
            channel_id: acme.board,
            event: ambre_murmure::message::MurmureEvent::Members { members },
        })
        .await;
    assert_eq!(
        frame.texts(".murmure-members-unproven .murmure-member-name"),
        ["Samia"]
    );
    assert_eq!(frame.texts(".murmure-member-doubt"), ["Unverified"]);
    assert_eq!(
        frame.texts(".murmure-members-signed .murmure-member-name"),
        ["Lea", "Karim"]
    );
    let claim = frame
        .texts(".murmure-members-claim[role=\"alert\"]")
        .concat();
    assert!(claim.contains("The server lists Samia"), "{claim}");
    assert!(!claim.contains("hold the key"), "{claim}");

    frame.click(".murmure-members-invite").await;
    assert!(frame.query(".murmure-invite-picker").is_some());
}

/// `MURMURE-976`, `MURMURE-978`: a public channel lists who joined it, and
/// says the whole space reads it. A direct message shows no role.
#[wasm_bindgen_test]
async fn a_public_channel_and_a_direct_message_say_who_reads_them() {
    use ambre_bus::{MemberStanding, Role};
    let acme = Acme::new();
    let frame = acme.frame().await;
    let listed = |channel_id, members| UiEvent::Channel {
        channel_id,
        event: ambre_murmure::message::MurmureEvent::Members { members },
    };
    let two = || {
        vec![
            channel_member("Lea", Role::Editor, MemberStanding::Verified),
            channel_member("Tom", Role::Editor, MemberStanding::Verified),
        ]
    };
    frame.absorb(listed(acme.general, two())).await;
    frame.absorb(listed(acme.direct, two())).await;
    frame.select("general").await;
    frame.click(".murmure-members-toggle").await;
    let claim = frame.texts(".murmure-members-claim").concat();
    assert!(
        claim.contains("Everyone in Acme can read #general."),
        "{claim}"
    );
    assert!(claim.contains("These 2 people joined it."), "{claim}");
    assert_eq!(
        frame.texts(".murmure-members [role=\"radio\"]"),
        ["In #general (2)", "In the space (0)"]
    );
    assert!(frame.query(".murmure-members-invite").is_none());

    frame.select("Direct message").await;
    frame.click(".murmure-members-toggle").await;
    assert_eq!(
        frame.texts(".murmure-members-claim"),
        ["Only the two of you hold the key. "]
    );
    assert_eq!(frame.query_all_len(".murmure-member-role"), 0);
}

/// `MURMURE-977`: a listing that fails shows no member of an older answer, and
/// Retry asks again.
#[wasm_bindgen_test]
async fn a_member_list_that_did_not_load_names_nobody_and_retries() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let rows = vec![channel_member(
        "Lea",
        ambre_bus::Role::Owner,
        ambre_bus::MemberStanding::Verified,
    )];
    let listed = |rows: &[ambre_bus::MemberInfo]| UiEvent::Channel {
        channel_id: acme.board,
        event: ambre_murmure::message::MurmureEvent::Members {
            members: rows.to_vec(),
        },
    };
    frame.absorb(listed(&rows)).await;
    frame.select("Private channel").await;
    frame.click(".murmure-members-toggle").await;
    assert_eq!(frame.texts(".murmure-member-name"), ["Lea"]);
    let (_, first) = frame.listing_asked();
    frame
        .absorb(UiEvent::ApiError {
            id: Some(first),
            request: ambre_bus::ApiRequest::ListDocumentMembers,
            failure: ambre_bus::ApiFailure::refused(ambre_bus::RefusalCode::Forbidden),
        })
        .await;
    assert!(frame.texts(".murmure-member-name").is_empty());
    assert!(
        frame
            .texts(".murmure-members-failed")
            .concat()
            .contains("The members did not load")
    );
    frame.click(".murmure-members-retry").await;
    let (channel, second) = frame.listing_asked();
    assert_eq!(channel, acme.board);
    assert_ne!(first, second);
    frame.absorb(listed(&rows)).await;
    assert_eq!(frame.texts(".murmure-member-name"), ["Lea"]);
}

/// Each refresh asks the Logic thread to send this user's presence on every
/// space of the sidebar (`MURMURE-445`). A space lost takes its member list
/// with it.
#[wasm_bindgen_test]
async fn a_refresh_reaches_every_space_and_a_space_lost_drops_its_members() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let now = Instant::<Authored>::new(1_700_000_000_000);
    let refresh = frame.relay.refresh_presence(now);
    assert!(
        matches!(
            refresh[..],
            [LogicCommand::Space {
                space_id,
                command: SpaceCommand::RefreshPresence { now: at },
            }] if space_id == acme.space && at == now
        ),
        "{refresh:?}"
    );
    assert!(frame.absorb(alice_and_bob(&acme).1).await.is_empty());
    frame.select("general").await;
    assert_eq!(frame.relay.shown_members().get_untracked().len(), 2);
    let lost = UiEvent::Space {
        space_id: acme.space,
        event: SpaceEvent::Left,
    };
    assert!(frame.absorb(lost).await.is_empty());
    assert!(frame.relay.refresh_presence(now).is_empty());
    assert!(frame.absorb(acme.members(&[])).await.len() == 1);
    assert!(frame.absorb(acme.catalogue()).await.is_empty());
    frame.select("general").await;
    assert!(
        frame.relay.shown_members().get_untracked().is_empty(),
        "the old list is gone"
    );
}

impl Frame {
    /// The field of the search box, once open.
    fn search_field(&self) -> web_sys::HtmlInputElement {
        self.query(".murmure-search-field")
            .expect("the search box is open")
            .dyn_into()
            .unwrap()
    }

    async fn type_search(&self, text: &str) {
        let input = self.search_field();
        input.set_value(text);
        input
            .dispatch_event(&web_sys::Event::new("input").unwrap())
            .unwrap();
        leptos::task::tick().await;
    }
}

/// The search box opens in the command bar and takes the caret
/// (`MURMURE-213`). Its words ask the Logic thread, and the answer lists
/// each match under its channel and the coverage (`MURMURE-149`). A match
/// opens its channel, and Escape closes the box. A field with no word asks
/// nothing (`MURMURE-946`).
#[wasm_bindgen_test]
async fn the_search_box_asks_lists_and_opens_a_match() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    assert!(frame.query(".murmure-search").is_none(), "closed at first");
    frame.relay.open_search();
    leptos::task::tick().await;
    let field = frame.search_field();
    assert!(
        frame.query(".ambre-commandbar .murmure-search").is_some(),
        "in the command bar"
    );
    assert_eq!(
        frame.inner.active_element(),
        Some(field.clone().into()),
        "the box takes the caret"
    );

    frame.type_search("  ").await;
    assert!(
        frame.sent.get_untracked().is_empty(),
        "no word asks nothing"
    );
    assert!(frame.query(".murmure-search-coverage").is_none());

    frame.type_search("budget").await;
    let asked = frame.sent.get_untracked();
    assert!(
        matches!(asked[..], [LogicCommand::SearchMessages { ref query }] if query.as_str() == "budget"),
        "{asked:?}"
    );
    let segment = Id::<Segment>::mint();
    let message = MessageView {
        id: Id::<Message>::mint(),
        author: Id::<User>::mint(),
        ts: Instant::<Authored>::new(1),
        text: "the budget for May".to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
        attachments: Vec::new(),
        reactions: Vec::new(),
        notice: None,
        edited: ambre_murmure::message::Revision::Original,
        deleted: ambre_murmure::message::Deletion::Live,
        thread: None,
        also_in_thread: None,
        call: None,
    };
    let answer = UiEvent::MessageSearch {
        query: ambre_core::Validated::<ambre_core::SearchQuery>::parse("budget".to_owned())
            .expect("a word"),
        channels: vec![ChannelMatches {
            channel_id: acme.general,
            covered: vec![segment],
            listed: ambre_core::Count::<ambre_murmure::message::Segments>::new(1),
            matches: vec![SearchMatch { segment, message }],
        }],
    };
    assert!(frame.absorb(answer).await.is_empty());
    assert_eq!(
        frame.texts(".murmure-search-coverage"),
        ["Searched 1 of 1 segment in 1 open channel"]
    );
    assert_eq!(
        frame.texts(".murmure-search-channel"),
        ["general1 of 1 segment"]
    );
    assert_eq!(frame.texts(".murmure-search-match"), ["the budget for May"]);

    frame.click(".murmure-search-match").await;
    assert!(
        frame.query(".murmure-search").is_none(),
        "a match closes it"
    );
    assert_eq!(
        frame.pane.get_untracked().shown_channel(),
        Some(acme.general)
    );
    assert!(matches!(
        frame.sent.get_untracked().last(),
        Some(LogicCommand::OpenChannel { channel_id }) if *channel_id == acme.general
    ));

    frame.relay.open_search();
    leptos::task::tick().await;
    let escape = web_sys::KeyboardEventInit::new();
    escape.set_key("Escape");
    let key = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &escape);
    frame.search_field().dispatch_event(&key.unwrap()).unwrap();
    leptos::task::tick().await;
    assert!(frame.query(".murmure-search").is_none(), "Escape closes it");
}

/// The results of a search stay inside the window at every width, the
/// phone included (`MURMURE-736`). Anchored on the box, they crossed the
/// left edge of a window of 1440 px. An invite link widens the bar past a
/// phone, and the open field then scrolled the page sideways.
#[wasm_bindgen_test]
async fn the_search_results_stay_inside_the_window_at_every_width() {
    let acme = Acme::new();
    for width in [360, 599, 600, 1024, 1025, 1440, 1920] {
        let frame = acme.frame_at(width).await;
        frame.select("general").await;
        frame.invite_link.set(Some(super::InviteLink {
            document_id: Id::<ambre_core::id::Document>::mint(),
            inviter: ambre_core::FixedBytes::from_array([7; 32]),
        }));
        frame.relay.open_search();
        leptos::task::tick().await;
        frame.search_field().focus().unwrap();
        frame.type_search("budget").await;
        let answer = UiEvent::MessageSearch {
            query: ambre_core::Validated::<ambre_core::SearchQuery>::parse("budget".to_owned())
                .expect("a word"),
            channels: Vec::new(),
        };
        assert!(frame.absorb(answer).await.is_empty());
        let _ = frame.frame.offset_width();
        let results = frame
            .query(".murmure-search-results")
            .expect("the results are open")
            .get_bounding_client_rect();
        assert!(results.width() > 0.0, "{width} px: the results show");
        assert!(
            results.left() >= 0.0,
            "{width} px: left edge {}",
            results.left()
        );
        assert!(
            results.right() <= f64::from(width),
            "{width} px: right edge {}",
            results.right()
        );
    }
}

/// The list of keys shows its keys on a phone as on a desktop. The chip of
/// a menu hides there, but the member opened this list to read them
/// (`MURMURE-542`).
#[wasm_bindgen_test]
async fn the_list_of_keys_shows_its_keys_at_every_width() {
    for width in [400, 1025] {
        let frame = Frame::new(width, channel()).await;
        assert_eq!(
            frame.width_of(".murmure-keys-key"),
            0.0,
            "closed at {width}"
        );
        frame.relay.keys.set(ambre_chrome::Openness::Open);
        leptos::task::tick().await;
        assert!(
            frame.width_of(".murmure-keys-key") > 0.0,
            "shown at {width}"
        );
        assert_eq!(frame.texts(".murmure-keys-key")[0], "Ctrl+K");
    }
}

/// The host tells the canvas it is on a desktop exactly where the stylesheet
/// shows a chord. The box of a thread names Alt+Enter only there (`MURMURE-544`).
#[wasm_bindgen_test]
async fn the_canvas_reads_the_desktop_width_as_the_stylesheet_does() {
    for (width, wide) in [(1024, false), (1025, true)] {
        let frame = Frame::new(width, channel()).await;
        let chip = frame.inner.create_element("kbd").unwrap();
        chip.set_class_name("ambre-kbd");
        chip.set_text_content(Some("Alt+Enter"));
        frame.inner.body().unwrap().append_child(&chip).unwrap();
        let window = frame.frame.content_window().unwrap();
        assert_eq!(crate::host::desktop_in(&window), wide, "at {width}");
        assert_eq!(frame.width_of(".ambre-kbd") > 0.0, wide, "chip at {width}");
    }
}

/// Each style of the composer takes the chord Prose binds to the same mark,
/// so a hand learns one chord per mark (`MURMURE-431`).
#[wasm_bindgen_test]
fn a_style_takes_the_chord_prose_binds_to_its_mark() {
    use ambre_murmure::message::TextStyle;
    use ambre_prose::ui::commands::{BOLD, CODE, COMMANDS, ITALIC, STRIKETHROUGH};

    for (chord, style) in ambre_murmure::ui::markers::MARK_CHORDS {
        let id = match style {
            TextStyle::Bold => BOLD,
            TextStyle::Italic => ITALIC,
            TextStyle::Strike => STRIKETHROUGH,
            TextStyle::Code => CODE,
            TextStyle::Link(_) | TextStyle::CodeBlock | TextStyle::Quote | TextStyle::List => {
                panic!("{style:?} takes no chord")
            }
        };
        let command = COMMANDS.iter().find(|c| c.id == id).unwrap();
        assert_eq!(
            command.keybindings,
            &[chord],
            "{style:?} takes another chord than Prose"
        );
    }
}

/// The format bar of the composer shows the Prose controls of the Murmure
/// marks alone, in Prose's order. Each takes the title Prose gives it
/// (`MURMURE-432`).
#[wasm_bindgen_test]
fn the_format_bar_shows_the_prose_controls_of_the_murmure_marks() {
    use ambre_murmure::message::TextStyle;
    use ambre_prose::ui::commands::{BOLD, CODE, COMMANDS, FORMAT_BAR, ITALIC, STRIKETHROUGH};

    let prose: Vec<_> = FORMAT_BAR.iter().map(|(id, _)| *id).collect();
    let mut at = Vec::new();
    for (style, label) in ambre_murmure::ui::markers::MARK_BAR {
        let id = match style {
            TextStyle::Bold => BOLD,
            TextStyle::Italic => ITALIC,
            TextStyle::Strike => STRIKETHROUGH,
            TextStyle::Code => CODE,
            TextStyle::Link(_) | TextStyle::CodeBlock | TextStyle::Quote | TextStyle::List => {
                panic!("{style:?} has no control")
            }
        };
        let command = COMMANDS.iter().find(|c| c.id == id).unwrap();
        // Both languages: the bar carries the very words of the Prose title.
        assert_eq!(command.title, label);
        at.push(prose.iter().position(|shown| *shown == id).unwrap());
    }
    assert!(at.is_sorted(), "the controls keep Prose's order: {at:?}");
}

/// The attribute `name` of the element `selector` names.
fn attribute(frame: &Frame, selector: &str, name: &str) -> Option<String> {
    frame.query(selector).and_then(|el| el.get_attribute(name))
}

/// A press on the head of a group folds it, and a second unfolds it (`MURMURE-720`). The head
/// is a button that takes the focus and carries its expanded state (`MURMURE-725`). Folded, the
/// group keeps the channel shown and counts what it hides (`MURMURE-721`, `MURMURE-722`). A fold
/// sends nothing to the Logic thread (`MURMURE-724`).
#[wasm_bindgen_test]
async fn a_folded_group_keeps_the_channel_shown_and_counts_the_rest() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.relay.pane.set(MurmurePane::channel(acme.board));
    frame
        .absorb(activity(acme.direct, ambre_bus::Activity::Active, None))
        .await;
    let head = ".murmure-section[data-group=\"private\"] .murmure-section-title";
    let button: web_sys::HtmlElement = frame.query(head).unwrap().dyn_into().unwrap();
    assert_eq!(button.tag_name(), "BUTTON");
    button.focus().unwrap();
    assert_eq!(
        frame.inner.active_element().as_ref(),
        Some(button.unchecked_ref::<web_sys::Element>())
    );
    assert_eq!(
        attribute(&frame, head, "aria-expanded").as_deref(),
        Some("true")
    );
    let before = frame.sent.get_untracked().len();
    frame.click(head).await;
    assert_eq!(
        attribute(&frame, head, "aria-expanded").as_deref(),
        Some("false")
    );
    assert_eq!(
        frame.texts(".murmure-section[data-group=\"private\"] .murmure-entry-name"),
        ["Private channel"],
        "the channel shown stays"
    );
    let direct = ".murmure-section[data-group=\"direct\"] .murmure-section-title";
    frame.click(direct).await;
    assert!(
        frame
            .texts(".murmure-section[data-group=\"direct\"] .murmure-entry-name")
            .is_empty(),
        "a quiet direct message folds away"
    );
    assert!(
        frame
            .query(".murmure-section[data-group=\"direct\"] .murmure-section-hidden .murmure-mark")
            .is_some(),
        "the head marks the hidden activity"
    );
    assert_eq!(
        frame.texts(".murmure-section[data-group=\"direct\"] .murmure-section-hidden"),
        ["1"]
    );
    frame.click(direct).await;
    assert_eq!(
        frame.texts(".murmure-section[data-group=\"direct\"] .murmure-entry-name"),
        ["Direct message"]
    );
    assert_eq!(
        frame.sent.get_untracked().len(),
        before,
        "a fold sends nothing"
    );
}

/// The top of the sidebar holds the space switcher, which names the space shown with its mark
/// (`MURMURE-711`, `MURMURE-754`). With no mark stored, the mark takes the initials of the name.
/// The switcher is a button that carries its expanded state (`MURMURE-714`). Its list shows
/// each space with its mark, a tick, a dot and its chord (`MURMURE-755`).
///
/// A choice shows that space and sends nothing (`MURMURE-712`, `MURMURE-713`). Its last row opens the screen of a
/// space (`MURMURE-756`). Neither opening sends anything (`MURMURE-775`).
#[wasm_bindgen_test]
async fn the_space_switcher_names_the_space_and_lists_each_one() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let switch = ".murmure-space-button";
    assert_eq!(frame.texts(".murmure-space-button-name"), ["Acme"]);
    assert_eq!(
        frame.texts(".murmure-space-button .murmure-space-mark"),
        ["AC"]
    );
    assert_eq!(
        attribute(
            &frame,
            ".murmure-space-button .murmure-space-mark",
            "data-colour"
        )
        .as_deref(),
        Some(ambre_bus::SpaceColour::of_space(acme.space).word())
    );
    assert_eq!(
        attribute(&frame, switch, "aria-expanded").as_deref(),
        Some("false")
    );
    frame.click(switch).await;
    assert_eq!(
        attribute(&frame, switch, "aria-expanded").as_deref(),
        Some("true")
    );
    assert_eq!(frame.texts(".murmure-space-row-name"), ["Acme"]);
    assert_eq!(
        frame.texts(".murmure-space-row .murmure-space-mark"),
        ["AC"]
    );
    assert_eq!(
        attribute(&frame, ".murmure-space-row", "aria-checked").as_deref(),
        Some("true")
    );
    assert!(
        frame
            .query(".murmure-space-row .murmure-space-tick")
            .is_some()
    );
    assert!(
        frame.query(".murmure-space-dot").is_none(),
        "a quiet space shows no dot"
    );
    // The open list takes the focus on its first row, which shows it by its
    // ground and draws no outline (`MURMURE-840`).
    let row = frame.query(".murmure-space-row").expect("a row");
    assert!(
        frame.inner.active_element().is_some_and(|e| e == row),
        "the first row holds the focus"
    );
    assert_eq!(
        frame.style_of(".murmure-space-row", "outline-style"),
        "none"
    );
    assert_ne!(
        frame.style_of(".murmure-space-row", "background-color"),
        "rgba(0, 0, 0, 0)",
        "the row of the space shown keeps a ground"
    );
    // The chord shows as the command table states it.
    assert_eq!(
        frame.texts(".murmure-space-row .ambre-kbd"),
        ["Alt+Shift+1"]
    );
    frame
        .absorb(activity(acme.general, ambre_bus::Activity::Active, None))
        .await;
    assert!(
        frame.query(".murmure-space-dot").is_none(),
        "the space shown lists its activity itself"
    );
    let (other, lounge) = (Id::<Space>::mint(), Id::<Channel>::mint());
    let mut channels = match acme.members(&[]) {
        UiEvent::MemberChannels { channels, .. } => channels,
        _ => Vec::new(),
    };
    channels.push(MemberChannel {
        channel_id: lounge,
        place: ChannelPlace::Public(other),
        members: None,
    });
    frame
        .absorb(UiEvent::MemberChannels {
            channels,
            spaces: vec![acme.space, other],
            names: Vec::new(),
            peers: Vec::new(),
        })
        .await;
    frame
        .absorb(activity(lounge, ambre_bus::Activity::Active, None))
        .await;
    assert_eq!(
        frame.query_all_len(".murmure-space-dot"),
        1,
        "another space with activity lights its dot"
    );
    let before = frame.sent.get_untracked().len();
    frame.click(".murmure-space-row").await;
    assert_eq!(frame.relay.space.get_untracked(), Some(acme.space));
    assert_eq!(
        attribute(&frame, switch, "aria-expanded").as_deref(),
        Some("false"),
        "the list closes"
    );
    assert_eq!(
        frame.sent.get_untracked().len(),
        before,
        "a switch sends nothing"
    );
    frame.click(switch).await;
    frame.click(".murmure-new-space-toggle").await;
    assert_eq!(
        frame.relay.space_screen.get_untracked(),
        ambre_chrome::Openness::Open
    );
    assert!(
        frame.query("dialog.murmure-space-screen[open]").is_some(),
        "the screen shows"
    );
    assert_eq!(
        frame.sent.get_untracked().len(),
        before,
        "the list and the screen open and send nothing"
    );
    assert_eq!(frame.relay.space.get_untracked(), Some(acme.space));
}

/// The sidebar draws the look of the mockup. A group heads in capitals (`MURMURE-758`). A public
/// channel starts with a hash, a private one with a lock, a direct message with an avatar
/// (`MURMURE-759`). Activity sets a name in bold (`MURMURE-760`). The mentions sit on a badge of
/// the mention colour, the rest in a plain count (`MURMURE-761`). The channel shown sits on the
/// surface, raised above the sunken ground of the sidebar (`MURMURE-762`).
#[wasm_bindgen_test]
async fn the_sidebar_draws_the_look_of_the_mockup() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    assert_eq!(
        frame.style_of(".murmure-section-title", "text-transform"),
        "uppercase"
    );
    let kind = |name: &str| {
        frame
            .entry(name)
            .query_selector(".murmure-entry-icon")
            .unwrap()
            .and_then(|icon| icon.get_attribute("data-kind"))
    };
    assert_eq!(kind("general").as_deref(), Some("public"));
    assert_eq!(kind("random").as_deref(), Some("public"));
    assert_eq!(kind("Private channel").as_deref(), Some("private"));
    let direct = frame.entry("Direct message");
    assert!(
        direct
            .query_selector(".murmure-entry-icon")
            .unwrap()
            .is_none()
    );
    assert_eq!(
        direct
            .query_selector(".murmure-entry-avatar")
            .unwrap()
            .and_then(|a| a.text_content())
            .as_deref(),
        Some("DM")
    );

    assert_eq!(frame.style_of(".murmure-entry", "font-weight"), "400");
    frame
        .absorb(activity(
            acme.sales,
            ambre_bus::Activity::Active,
            Some((3, 1)),
        ))
        .await;
    assert_eq!(
        frame
            .entry("sales")
            .get_attribute("data-activity")
            .as_deref(),
        Some("true")
    );
    assert_eq!(
        frame.style_of(".murmure-entry[data-activity=\"true\"]", "font-weight"),
        "650"
    );
    let [r, g, b, _] = ambre_canvas::theme::CHROME_LIGHT
        .mention
        .to_rgba8()
        .to_u8_array();
    assert_eq!(
        frame.style_of(".murmure-mention-badge", "background-color"),
        format!("rgb({r}, {g}, {b})")
    );
    assert_eq!(
        frame.style_of(".murmure-count", "background-color"),
        "rgba(0, 0, 0, 0)",
        "a plain count"
    );

    frame.select("general").await;
    let rgb = |c: ambre_draw::Color| {
        let [r, g, b, _] = c.to_rgba8().to_u8_array();
        format!("rgb({r}, {g}, {b})")
    };
    assert_eq!(
        frame.style_of(".murmure-entry[aria-current=\"page\"]", "background-color"),
        rgb(ambre_canvas::theme::CHROME_LIGHT.surface)
    );
    assert_eq!(
        frame.style_of(".ambre-sidebar", "background-color"),
        rgb(ambre_canvas::theme::CHROME_LIGHT.surface_2)
    );
    assert_ne!(
        frame.style_of(".murmure-entry[aria-current=\"page\"]", "box-shadow"),
        "none"
    );
}

/// The screen that creates or joins a space shows the create above the join
/// (`MURMURE-764`). Blank fields keep their buttons off (`MURMURE-766`). The initials follow the
/// name until the user types their own (`MURMURE-765`). A create sends the name, the initials
/// and the colour, then shows the new space (`MURMURE-767`). A link cut short says so
/// and joins nothing (`MURMURE-768`), and a whole link shows the pin it carries
/// (`MURMURE-769`). Typing sends nothing (`MURMURE-776`).
#[wasm_bindgen_test]
async fn the_screen_creates_a_space_and_reads_a_link() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.relay.open_space_screen();
    leptos::task::tick().await;
    // The title holds the focus, so no control draws a ring as the screen opens
    // (`MURMURE-842`). The page behind is dimmed and sharp (`MURMURE-841`).
    let title = frame.query(".murmure-sj-title").expect("the title");
    assert!(
        frame.inner.active_element().is_some_and(|e| e == title),
        "the title takes the focus"
    );
    assert_eq!(frame.style_of(".murmure-sj-title", "outline-style"), "none");
    let dialog = frame
        .query("dialog.murmure-space-screen")
        .expect("the screen");
    let backdrop = frame
        .frame
        .content_window()
        .unwrap()
        .get_computed_style_with_pseudo_elt(&dialog, "::backdrop")
        .unwrap()
        .unwrap();
    assert_eq!(
        backdrop.get_property_value("backdrop-filter").unwrap(),
        "none"
    );
    assert_eq!(
        backdrop.get_property_value("background-color").unwrap(),
        resolved(&frame.inner, "var(--scrim)")
    );
    let forms = frame.texts("dialog.murmure-space-screen form .murmure-sj-label");
    assert_eq!(forms, ["Create a space", "Join a space"]);
    let disabled = |selector: &str| {
        frame
            .query(selector)
            .and_then(|el| el.dyn_into::<web_sys::HtmlButtonElement>().ok())
            .map(|b| b.disabled())
    };
    assert_eq!(disabled(".murmure-sj-primary"), Some(true));
    assert_eq!(disabled(".murmure-sj-join"), Some(true));
    assert_eq!(
        attribute(&frame, ".murmure-sj-mark", "data-blank").as_deref(),
        Some("true")
    );

    frame
        .type_into(".murmure-new-space-field", "Climbing Club")
        .await;
    assert_eq!(frame.texts(".murmure-sj-mark"), ["CC"]);
    assert_eq!(disabled(".murmure-sj-primary"), Some(false));
    frame.type_into(".murmure-new-space-initials", "cl").await;
    frame
        .type_into(".murmure-new-space-field", "Climbing Club of Lyon")
        .await;
    assert_eq!(
        frame.texts(".murmure-sj-mark"),
        ["CL"],
        "typed initials stay"
    );
    frame
        .click(".murmure-space-swatch[data-colour=\"blue\"]")
        .await;
    assert_eq!(
        attribute(&frame, ".murmure-sj-mark", "data-colour").as_deref(),
        Some("blue")
    );
    assert!(
        frame.sent.get_untracked().is_empty(),
        "typing sends nothing (`MURMURE-776`)"
    );
    let form: web_sys::HtmlFormElement = frame
        .query("form.murmure-new-space")
        .unwrap()
        .dyn_into()
        .unwrap();
    form.request_submit().unwrap();
    leptos::task::tick().await;
    let sent = frame.sent.get_untracked();
    let Some(LogicCommand::CreateSpace {
        space_id,
        name,
        mark,
        ..
    }) = sent.last()
    else {
        panic!("one space created: {sent:?}");
    };
    assert_eq!(name.as_str(), "Climbing Club of Lyon");
    assert_eq!(mark.initials.as_str(), "CL");
    assert_eq!(mark.colour, ambre_bus::SpaceColour::Blue);
    assert_eq!(frame.relay.space.get_untracked(), Some(*space_id));
    assert_eq!(
        frame.relay.space_screen.get_untracked(),
        ambre_chrome::Openness::Closed
    );

    frame.relay.open_space_screen();
    leptos::task::tick().await;
    let pin = "7a".repeat(32);
    let whole = format!("https://ambre.example/murmure#inviter={pin}");
    frame
        .type_into(".murmure-join-space-field", &whole[..whole.len() - 6])
        .await;
    assert_eq!(disabled(".murmure-sj-join"), Some(false));
    let before = frame.sent.get_untracked().len();
    let join: web_sys::HtmlFormElement = frame
        .query("form.murmure-join-space")
        .unwrap()
        .dyn_into()
        .unwrap();
    join.request_submit().unwrap();
    leptos::task::tick().await;
    assert!(
        frame
            .texts(".murmure-join-note[data-tone=\"refused\"]")
            .concat()
            .contains("This link is cut short."),
        "{:?}",
        frame.texts(".murmure-join-note")
    );
    assert_eq!(
        frame.sent.get_untracked().len(),
        before,
        "a cut link joins nothing"
    );
    frame.type_into(".murmure-join-space-field", &whole).await;
    assert_eq!(frame.texts(".murmure-pin"), ["7A7A-7A7A-7A7A-7A7A"]);
    assert!(
        frame
            .query(".murmure-join-note[data-tone=\"refused\"]")
            .is_none()
    );
}

/// A space with no channel says so in its sidebar. Its box holds the controls that create a
/// channel and invite people, as its owner may (`MURMURE-773`). A space with channels holds them
/// after its channel list instead.
#[wasm_bindgen_test]
async fn an_empty_space_says_so_and_offers_its_controls() {
    let space = Id::<Space>::mint();
    let frame = Frame::with(1025, MurmureRelay::new()).await;
    frame
        .absorb(UiEvent::MemberChannels {
            channels: Vec::new(),
            spaces: vec![space],
            names: Vec::new(),
            peers: Vec::new(),
        })
        .await;
    frame
        .absorb(UiEvent::Space {
            space_id: space,
            event: SpaceEvent::Catalogue {
                name: Some(
                    ambre_core::Validated::<ambre_core::Name>::parse("Climbing Club").unwrap(),
                ),
                mark: Some(ambre_bus::SpaceMark {
                    initials: ambre_core::Validated::<ambre_bus::SpaceInitials>::parse("CC")
                        .unwrap(),
                    colour: ambre_bus::SpaceColour::Teal,
                }),
                role: ambre_bus::Role::Owner,
                categories: Vec::new(),
                channels: Vec::new(),
            },
        })
        .await;
    assert_eq!(
        frame.texts(".murmure-space-button .murmure-space-mark"),
        ["CC"]
    );
    assert!(
        frame
            .texts(".murmure-empty-space p")
            .concat()
            .contains("No channel yet. Only you are in this space."),
        "{:?}",
        frame.texts(".murmure-empty-space")
    );
    assert!(
        frame
            .query(".murmure-empty-space .murmure-new-channel-toggle")
            .is_some()
    );
    assert!(
        frame
            .query(".murmure-empty-space .murmure-space-invite-toggle")
            .is_some()
    );
    assert!(frame.query(".murmure-space-actions").is_none());

    let acme = Acme::new();
    let frame = acme.frame().await;
    assert!(frame.query(".murmure-empty-space").is_none());
}

/// Under the phone width, the switcher opens its spaces on a sheet from the bottom edge
/// (`MURMURE-757`). The screen takes the whole view, with a way back (`MURMURE-774`).
#[wasm_bindgen_test]
async fn a_phone_opens_the_spaces_on_a_sheet_and_the_screen_on_the_whole_view() {
    let acme = Acme::new();
    let frame = acme.frame_at(390).await;
    frame.click(".murmure-space-button").await;
    assert_eq!(frame.style_of(".murmure-space-menu", "position"), "fixed");
    assert_eq!(frame.style_of(".murmure-space-menu", "bottom"), "0px");
    assert_eq!(
        frame.style_of(".murmure-space-menu-title", "display"),
        "block"
    );
    frame.click(".murmure-new-space-toggle").await;
    assert_eq!(frame.width_of("dialog.murmure-space-screen"), 390.0);
    assert_eq!(frame.style_of(".murmure-sj-back", "display"), "grid");
    assert_eq!(frame.style_of(".murmure-sj-close", "display"), "none");
    frame.click(".murmure-sj-back").await;
    assert_eq!(
        frame.relay.space_screen.get_untracked(),
        ambre_chrome::Openness::Closed
    );
}

/// Under the phone width, the channel list carries a bar of tabs on its bottom edge
/// (`MURMURE-715`). Each tab is a button with its name and its selected state (`MURMURE-719`). The tab
/// of direct messages shows them alone and sends nothing (`MURMURE-717`, `MURMURE-718`). A
/// channel shows no bar (`MURMURE-716`), and a desktop none either.
#[wasm_bindgen_test]
async fn the_bar_of_tabs_shows_on_the_phone_list_alone() {
    let acme = Acme::new();
    let frame = Frame::with(390, MurmureRelay::new()).await;
    frame.absorb(acme.members(&[])).await;
    frame.absorb(acme.catalogue()).await;
    leptos::task::tick().await;
    assert!(
        frame.width_of(".murmure-tabs") > 0.0,
        "the list carries the bar"
    );
    assert_eq!(
        frame.texts(".murmure-tabs [role=\"radio\"]"),
        ["Channels", "Direct messages", "Search"]
    );
    let tab = ".murmure-tabs [aria-label=\"Direct messages\"]";
    assert_eq!(
        attribute(&frame, tab, "aria-checked").as_deref(),
        Some("false")
    );
    let before = frame.sent.get_untracked().len();
    frame.click(tab).await;
    assert_eq!(
        attribute(&frame, tab, "aria-checked").as_deref(),
        Some("true")
    );
    assert_eq!(frame.texts(".murmure-entry-name"), ["Direct message"]);
    assert_eq!(
        frame.sent.get_untracked().len(),
        before,
        "a tab sends nothing"
    );
    frame.relay.pane.set(MurmurePane::channel(acme.general));
    leptos::task::tick().await;
    assert_eq!(
        frame.width_of(".murmure-tabs"),
        0.0,
        "a channel keeps its height"
    );
    let wide = acme.frame().await;
    assert_eq!(
        wide.width_of(".murmure-tabs"),
        0.0,
        "a desktop shows no bar"
    );
}

/// The bar of tabs sits on the bottom edge of a phone, whether the list is shorter than the
/// screen or longer (`MURMURE-715`).
#[wasm_bindgen_test]
async fn the_bar_of_tabs_sits_on_the_bottom_edge_of_a_phone() {
    let acme = Acme::new();
    for height in [800_u32, 240] {
        let frame = Frame::sized(390, height, MurmureRelay::new()).await;
        frame.absorb(acme.members(&[])).await;
        frame.absorb(acme.catalogue()).await;
        leptos::task::tick().await;
        let bar = frame
            .query(".murmure-tabs")
            .expect("the list carries the bar")
            .get_bounding_client_rect();
        let list = frame
            .query(".murmure-channel-list")
            .expect("the list")
            .get_bounding_client_rect();
        assert!(
            (bar.bottom() - f64::from(height)).abs() < 0.5,
            "the bar ends on the bottom edge of a {height} px phone, at {}",
            bar.bottom()
        );
        if height == 240 {
            assert!(
                list.bottom() > f64::from(height),
                "the list runs past the screen"
            );
        }
    }
}

/// Under the phone width the channel list holds the switcher and the search on one row. No empty
/// row stands above it, in either theme (`MURMURE-873`). The search opens the search of the list.
/// A tablet keeps its command bar and lays out no such search.
#[wasm_bindgen_test]
async fn a_phone_list_keeps_the_search_on_the_switcher_row() {
    let acme = Acme::new();
    for theme in ["light", "dark"] {
        let frame = acme.frame_at(390).await;
        frame
            .inner
            .document_element()
            .unwrap()
            .set_attribute("data-theme", theme)
            .unwrap();
        leptos::task::tick().await;
        let rect = |selector: &str| {
            frame
                .query(selector)
                .unwrap_or_else(|| panic!("{selector} in the {theme} theme"))
                .get_bounding_client_rect()
        };
        assert!(
            !on_screen(&frame, ".ambre-commandbar"),
            "no empty row over the {theme} list"
        );
        let (header, switch, search) = (
            rect(".ambre-header"),
            rect(".murmure-space-button"),
            rect(".murmure-switch-search"),
        );
        assert!(
            search.width() > 0.0,
            "the search shows in the {theme} theme"
        );
        assert!(
            (switch.top() + switch.height() / 2.0 - search.top() - search.height() / 2.0).abs()
                < 1.0,
            "the search sits on the row of the switcher"
        );
        assert!(search.left() >= switch.right(), "after the switcher");
        assert!(
            switch.top() - header.bottom() < 24.0,
            "the switcher heads the list, at {}",
            switch.top() - header.bottom()
        );
        assert_eq!(
            attribute(&frame, ".murmure-switch-search", "aria-label").as_deref(),
            Some("Search messages")
        );
        frame.click(".murmure-switch-search").await;
        assert_eq!(
            frame.relay.tab.get_untracked(),
            ambre_murmure::PhoneTab::Search
        );
        assert!(
            on_screen(&frame, ".murmure-search"),
            "the search of the list opens"
        );
    }
    let tablet = acme.frame_at(600).await;
    assert!(!on_screen(&tablet, ".murmure-switch-search"));
    assert!(on_screen(&tablet, ".ambre-commandbar"));
}

/// A sidebar entry whose channel holds a live call shows a call mark and the count of its
/// participants, and no name (`MURMURE-689`). The entry of the channel shown adds their initials
/// (`MURMURE-690`). An answer of no state takes the mark away.
#[wasm_bindgen_test]
async fn a_live_call_shows_its_mark_its_count_and_its_faces_on_the_channel_shown() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let call = Id::<ambre_core::id::Call>::mint();
    let seated = vec![Id::<User>::mint(), Id::<User>::mint()];
    let answer = |members| UiEvent::Channel {
        channel_id: acme.sales,
        event: ambre_murmure::message::MurmureEvent::CallMembers { call, members },
    };
    frame
        .absorb(answer(ambre_bus::CallMembers::Live(seated)))
        .await;
    let sales = frame.entry("sales");
    let mark = sales
        .query_selector(".murmure-call-live")
        .unwrap()
        .expect("the call mark");
    assert_eq!(
        mark.get_attribute("aria-label").as_deref(),
        Some("Call in progress, 2 in it")
    );
    assert_eq!(
        mark.query_selector(".murmure-call-live-count")
            .unwrap()
            .and_then(|c| c.text_content())
            .as_deref(),
        Some("2")
    );
    assert_eq!(
        mark.query_selector_all(".murmure-call-face")
            .unwrap()
            .length(),
        0
    );
    frame.select("sales").await;
    let mark = frame
        .entry("sales")
        .query_selector(".murmure-call-live")
        .unwrap()
        .expect("the call mark");
    assert_eq!(
        mark.query_selector_all(".murmure-call-face")
            .unwrap()
            .length(),
        2
    );
    frame.absorb(answer(ambre_bus::CallMembers::Gone)).await;
    assert!(
        frame
            .entry("sales")
            .query_selector(".murmure-call-live")
            .unwrap()
            .is_none(),
        "a call the relay holds no state of leaves"
    );
}

/// A call of ten draws four faces on the entry of the channel shown, in their order of arrival,
/// then `+6` (`MURMURE-690`). The sidebar scrolls across in no direction, and every count it
/// holds stays inside it (`MURMURE-871`).
#[wasm_bindgen_test]
async fn a_crowded_call_keeps_four_faces_and_every_count_in_view() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame
        .absorb(activity(
            acme.general,
            ambre_bus::Activity::Active,
            Some((5, 2)),
        ))
        .await;
    let seated: Vec<_> = (0..10).map(|_| Id::<User>::mint()).collect();
    frame
        .absorb(UiEvent::Channel {
            channel_id: acme.sales,
            event: ambre_murmure::message::MurmureEvent::CallMembers {
                call: Id::<ambre_core::id::Call>::mint(),
                members: ambre_bus::CallMembers::Live(seated),
            },
        })
        .await;
    frame.select("sales").await;
    let mark = frame
        .entry("sales")
        .query_selector(".murmure-call-live")
        .unwrap()
        .expect("the call mark");
    assert_eq!(
        mark.query_selector_all(".murmure-call-face")
            .unwrap()
            .length(),
        4,
        "four faces"
    );
    assert_eq!(
        mark.query_selector(".murmure-call-more")
            .unwrap()
            .and_then(|m| m.text_content())
            .as_deref(),
        Some("+6")
    );
    assert!(
        mark.query_selector(".murmure-call-live-count")
            .unwrap()
            .is_none(),
        "the faces stand for the count on the channel shown"
    );
    let body = frame.query(".ambre-sidebar-body").expect("the sidebar");
    assert!(
        body.scroll_width() <= body.client_width(),
        "the sidebar scrolls across: {} over {}",
        body.scroll_width(),
        body.client_width()
    );
    let right = body.get_bounding_client_rect().right();
    let counts = frame
        .inner
        .query_selector_all(".murmure-count, .murmure-mention-badge, .murmure-call-live-count")
        .unwrap();
    assert!(
        counts.length() >= 3,
        "the counts of general and of the call"
    );
    for i in 0..counts.length() {
        let count: web_sys::Element = counts.item(i).unwrap().dyn_into().unwrap();
        assert!(
            count.get_bounding_client_rect().right() <= right,
            "a count past the edge of the sidebar"
        );
    }
}

/// Under the entry of the channel shown, a live call the page is not in reads that a call is
/// in progress. The line counts the time since its call message (`MURMURE-763`). Each face
/// takes the identity colour of its member. Another channel shows no such line.
#[wasm_bindgen_test]
async fn the_channel_shown_reads_since_when_its_call_runs() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let call = Id::<ambre_core::id::Call>::mint();
    let started = js_sys::Date::now() as u64 - 65_000;
    let message = MessageView {
        id: Id::<Message>::mint(),
        author: Id::<User>::mint(),
        ts: Instant::<Authored>::new(started),
        text: String::new(),
        mentions: Vec::new(),
        styles: Vec::new(),
        attachments: Vec::new(),
        reactions: Vec::new(),
        notice: None,
        edited: ambre_murmure::message::Revision::Original,
        deleted: ambre_murmure::message::Deletion::Live,
        thread: None,
        also_in_thread: None,
        call: Some(ambre_murmure::message::CallView {
            call,
            end: ambre_murmure::message::CallEnd::Open,
            members: None,
        }),
    };
    frame
        .absorb(UiEvent::Channel {
            channel_id: acme.sales,
            event: ambre_murmure::message::MurmureEvent::Messages {
                segment: Id::<Segment>::mint(),
                messages: vec![message],
            },
        })
        .await;
    let ada = Id::<User>::mint();
    frame
        .absorb(UiEvent::Channel {
            channel_id: acme.sales,
            event: ambre_murmure::message::MurmureEvent::CallMembers {
                call,
                members: ambre_bus::CallMembers::Live(vec![ada]),
            },
        })
        .await;
    assert!(
        frame.query(".murmure-call-since").is_none(),
        "not on a channel not shown"
    );
    frame.select("sales").await;
    let line = frame.texts(".murmure-call-since").concat();
    assert!(line.starts_with("Call in progress "), "{line}");
    let clock = frame.texts(".murmure-call-since-clock").concat();
    assert!(clock == "01:05" || clock == "01:06", "{clock}");
    let [r, g, b, _] = ambre_draw::peer_color(&ada).to_rgba8().to_u8_array();
    assert_eq!(
        frame.style_of(".murmure-call-face", "background-color"),
        format!("rgb({r}, {g}, {b})")
    );
}

/// While the page is in a call and shows another channel, it shows the call away from its
/// channel (`MURMURE-696`). Each control names itself, and mute carries its pressed state
/// (`MURMURE-693`). The way back shows the channel of the call, where the float leaves
/// (`MURMURE-700`), and nothing is sent (`MURMURE-702`). Under the phone width, the pill keeps
/// mute and hang up alone (`MURMURE-697`). The float reads a phase of its own here, since other
/// tests move the phase of the page while this one waits.
#[wasm_bindgen_test]
async fn the_call_floats_away_from_its_channel_and_brings_it_back() {
    use super::call_bar::{CallBar, CallFloat};
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    let acme = Acme::new();
    for width in [1025, 390] {
        let frame = Frame::with(width, MurmureRelay::new()).await;
        frame.absorb(acme.members(&[])).await;
        frame.absorb(acme.catalogue()).await;
        frame.relay.pane.set(MurmurePane::channel(acme.board));
        let root = frame.inner.create_element("div").unwrap();
        root.set_class_name("float-root");
        frame.inner.body().unwrap().append_child(&root).unwrap();
        let phase = RwSignal::new(CallPhase::InCall(Microphone::Live));
        let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
        let (pane, relay) = (frame.relay.pane, frame.relay);
        crate::call::where_from().set(Some((acme.sales, crate::host::now())));
        let handle = mount_to(root.clone().unchecked_into(), move || {
            view! { <CallFloat pane=pane phase=Signal::from(phase) relay=relay cover=cover /> }
        });
        // The header of another channel offers no call control: the float holds them
        // (`MURMURE-728`).
        let bar_root = frame.inner.create_element("div").unwrap();
        frame.inner.body().unwrap().append_child(&bar_root).unwrap();
        let bar = mount_to(bar_root.clone().unchecked_into(), move || {
            view! { <CallBar pane=pane phase=Signal::from(phase) relay=relay /> }
        });
        leptos::task::tick().await;
        let in_bar = |selector: &str| bar_root.query_selector(selector).unwrap().is_some();
        assert!(!in_bar(".murmure-call-mute") && !in_bar(".murmure-call-hang-up"));
        let within = |selector: &str| root.query_selector(selector).unwrap();
        let float = within(".murmure-call-float").expect("the call floats");
        assert_eq!(
            float.get_attribute("aria-label").as_deref(),
            Some("Call in progress")
        );
        assert_eq!(
            within(".murmure-float-channel")
                .and_then(|c| c.text_content())
                .as_deref(),
            Some("#sales")
        );
        let label = |selector: &str| within(selector).and_then(|b| b.get_attribute("aria-label"));
        assert_eq!(label(".murmure-call-mute").as_deref(), Some("Mute"));
        assert_eq!(label(".murmure-call-hang-up").as_deref(), Some("Hang up"));
        let shown = |selector: &str| {
            within(selector).is_some_and(|el| el.get_bounding_client_rect().width() > 0.0)
        };
        assert!(shown(".murmure-call-mute") && shown(".murmure-call-hang-up"));
        assert_eq!(shown(".murmure-call-camera"), width > 599, "{width}");
        assert_eq!(shown(".murmure-float-back"), width > 599, "{width}");
        // The pill of a phone opens on a phone, and tints hang up darker on its green ground
        // (`MURMURE-836`). The bubble keeps hang up on the error ink.
        two_frames().await;
        assert_eq!(shown(".murmure-float-phone"), width <= 599, "{width}");
        let hang_up = within(".murmure-call-hang-up").unwrap();
        let ground = frame
            .frame
            .content_window()
            .unwrap()
            .get_computed_style(&hang_up)
            .unwrap()
            .unwrap()
            .get_property_value("background-color")
            .unwrap();
        if width > 599 {
            assert_eq!(ground, frame.token("--error"), "{width}");
        } else {
            assert_ne!(ground, frame.token("--error"), "{width}");
            assert_ne!(ground, "rgba(0, 0, 0, 0)", "{width}");
        }
        let before = frame.sent.get_untracked().len();
        let grip: web_sys::HtmlElement = within(".murmure-float-grip").unwrap().unchecked_into();
        grip.click();
        leptos::task::tick().await;
        assert_eq!(
            frame.relay.pane.get_untracked().shown_channel(),
            Some(acme.sales)
        );
        assert!(
            within(".murmure-call-float").is_none(),
            "its channel in view"
        );
        assert!(
            in_bar(".murmure-call-mute") && in_bar(".murmure-call-hang-up"),
            "the header of the channel of the call holds them again"
        );
        assert_eq!(
            frame.sent.get_untracked().len(),
            before,
            "the way back sends nothing"
        );
        crate::call::where_from().set(None);
        drop(bar);
        drop(handle);
    }
}

/// The colour `css` resolves to in `doc`, as a computed style reads it, so a token and a colour
/// the page sets compare alike.
fn resolved(doc: &web_sys::Document, css: &str) -> String {
    let probe: web_sys::HtmlElement = doc.create_element("span").unwrap().unchecked_into();
    probe.style().set_property("color", css).unwrap();
    doc.body().unwrap().append_child(&probe).unwrap();
    let read = computed(&probe, "color");
    probe.remove();
    read
}

/// The computed value of `property` on `el`.
fn computed(el: &web_sys::Element, property: &str) -> String {
    web_sys::window()
        .unwrap()
        .get_computed_style(el)
        .unwrap()
        .unwrap()
        .get_property_value(property)
        .unwrap()
}

/// `MURMURE-796`: over the phone width the bubble draws as the mockup. The grip names the channel
/// after a hash and the time in the success colour. Each face is an avatar on the identity
/// colour of its member, and a ring marks the member who speaks. The controls sit under a rule,
/// and hang up paints the error colour.
#[wasm_bindgen_test]
async fn the_bubble_draws_the_faces_and_the_controls_of_the_mockup() {
    use super::call_bar::CallFloat;
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    let acme = Acme::new();
    let frame = Frame::with(1025, MurmureRelay::new()).await;
    frame.absorb(acme.members(&[])).await;
    frame.absorb(acme.catalogue()).await;
    frame.relay.pane.set(MurmurePane::channel(acme.board));
    let root = frame.inner.create_element("div").unwrap();
    frame.inner.body().unwrap().append_child(&root).unwrap();
    let phase = crate::call::phase();
    phase.set(CallPhase::InCall(Microphone::Live));
    let shown = Signal::from(phase.clone());
    let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
    let (pane, relay) = (frame.relay.pane, frame.relay);
    let (lea, karim) = (Id::<User>::mint(), Id::<User>::mint());
    let participants = crate::call_volumes::participants();
    crate::call::where_from().set(Some((acme.sales, crate::host::now())));
    let handle = mount_to(root.clone().unchecked_into(), move || {
        view! { <CallFloat pane=pane phase=shown relay=relay cover=cover /> }
    });
    crate::call_stage::heard(karim);
    participants.set(vec![lea, karim]);
    two_frames().await;
    let doc = &frame.inner;
    let within = |selector: &str| root.query_selector(selector).unwrap().unwrap();
    assert_eq!(
        within(".murmure-float-hash").text_content().as_deref(),
        Some("#")
    );
    assert_eq!(
        computed(&within(".murmure-float-clock"), "color"),
        resolved(doc, "var(--success)")
    );
    let faces = root.query_selector_all(".murmure-float-face").unwrap();
    assert_eq!(faces.length(), 2);
    let face = |i: u32| -> web_sys::Element { faces.item(i).unwrap().unchecked_into() };
    for (i, member) in [(0, lea), (1, karim)] {
        assert_eq!(
            computed(&face(i), "background-color"),
            resolved(doc, &ambre_draw::peer_rgb(&member).to_string()),
            "the identity colour of each face"
        );
    }
    assert_eq!(face(0).get_attribute("data-voice"), None);
    assert_eq!(
        face(1).get_attribute("data-voice").as_deref(),
        Some("speaks")
    );
    assert_eq!(computed(&face(0), "box-shadow"), "none");
    assert_ne!(
        computed(&face(1), "box-shadow"),
        "none",
        "the speaker is ringed"
    );
    let controls = within(".murmure-float-controls");
    assert_eq!(computed(&controls, "border-top-style"), "solid");
    // A chevron beside mute and another beside the camera open the device panel inside the
    // bubble (`MURMURE-845`).
    assert!(
        controls
            .query_selector(".murmure-call-mute + .murmure-call-devices-microphone")
            .unwrap()
            .is_some()
    );
    assert!(
        controls
            .query_selector(".murmure-call-camera + .murmure-call-devices-camera")
            .unwrap()
            .is_some()
    );
    let chevron: web_sys::HtmlElement = within(".murmure-call-devices-microphone").unchecked_into();
    chevron.click();
    two_frames().await;
    assert!(
        root.query_selector(".murmure-call-float .murmure-call-panel .murmure-call-microphone")
            .unwrap()
            .is_some(),
        "the bubble holds the device panel"
    );
    chevron.click();
    two_frames().await;
    assert!(
        root.query_selector(".murmure-call-panel")
            .unwrap()
            .is_none()
    );
    assert_eq!(
        computed(&within(".murmure-call-hang-up"), "background-color"),
        resolved(doc, "var(--error)")
    );
    participants.set(Vec::new());
    crate::call::where_from().set(None);
    phase.set(CallPhase::Idle);
    drop(handle);
}

/// `MURMURE-849`, `MURMURE-850`, `MURMURE-851`: over the phone width the bubble rests 20 px from
/// the side and 46 px from the foot. It rounds its corners by 16 px, and three faint dots end its
/// grip. A member who follows a presenter finds it at the bottom corner opposite the panel.
#[wasm_bindgen_test]
async fn the_bubble_rests_clear_of_the_corner_and_opposite_a_followed_panel() {
    use super::call_bar::CallFloat;
    use ambre_client_core::PanelSide;
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    use ambre_murmure::ui::call_float::Following;
    let acme = Acme::new();
    let frame = Frame::with(1025, MurmureRelay::new()).await;
    frame.absorb(acme.members(&[])).await;
    frame.absorb(acme.catalogue()).await;
    frame.relay.pane.set(MurmurePane::channel(acme.board));
    let root = frame.inner.create_element("div").unwrap();
    frame.inner.body().unwrap().append_child(&root).unwrap();
    let phase = RwSignal::new(CallPhase::InCall(Microphone::Live));
    let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
    let side = RwSignal::new(PanelSide::Right);
    let (pane, relay) = (frame.relay.pane, frame.relay);
    crate::call::where_from().set(Some((acme.sales, crate::host::now())));
    let handle = mount_to(root.clone().unchecked_into(), move || {
        view! {
            <CallFloat
                pane=pane
                phase=Signal::from(phase)
                relay=relay
                cover=cover
                panel_side=Signal::from(side)
            />
        }
    });
    two_frames().await;
    let doc = &frame.inner;
    let within = |selector: &str| root.query_selector(selector).unwrap().unwrap();
    let bubble = within(".murmure-call-float");
    let corner = || bubble.get_attribute("data-corner").unwrap_or_default();
    assert_eq!(corner(), "bottom-right");
    assert_eq!(computed(&bubble, "right"), "20px");
    assert_eq!(computed(&bubble, "bottom"), "46px");
    assert_eq!(computed(&bubble, "border-top-left-radius"), "16px");
    let dots = within(".murmure-float-grip .murmure-float-clock + .murmure-float-handle");
    assert!(
        dots.query_selector("svg").unwrap().is_some(),
        "the dots draw"
    );
    assert_eq!(computed(&dots, "color"), resolved(doc, "var(--text-faint)"));
    let following = crate::call_stage::following();
    following.set(Following::Presenter(Id::<User>::mint()));
    two_frames().await;
    assert_eq!(corner(), "bottom-left", "opposite a panel on the right");
    assert_eq!(computed(&bubble, "left"), "20px");
    side.set(PanelSide::Left);
    two_frames().await;
    assert_eq!(corner(), "bottom-right", "opposite a panel on the left");
    following.set(Following::Free);
    two_frames().await;
    assert_eq!(corner(), "bottom-right");
    crate::call::where_from().set(None);
    drop(handle);
    root.remove();
}

/// `MURMURE-703`: the bubble follows a drag of its grip, and its release rests
/// it in the nearest corner. A move with no press leaves it in place.
#[wasm_bindgen_test]
async fn a_drag_of_the_bubble_moves_it_to_the_nearest_corner() {
    use super::call_bar::CallFloat;
    use ambre_client_core::PanelSide;
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    let acme = Acme::new();
    let frame = Frame::with(1025, MurmureRelay::new()).await;
    frame.absorb(acme.members(&[])).await;
    frame.absorb(acme.catalogue()).await;
    frame.relay.pane.set(MurmurePane::channel(acme.board));
    let root = frame.inner.create_element("div").unwrap();
    frame.inner.body().unwrap().append_child(&root).unwrap();
    let phase = RwSignal::new(CallPhase::InCall(Microphone::Live));
    let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
    let side = RwSignal::new(PanelSide::Right);
    let (pane, relay) = (frame.relay.pane, frame.relay);
    crate::call::where_from().set(Some((acme.sales, crate::host::now())));
    let handle = mount_to(root.clone().unchecked_into(), move || {
        view! {
            <CallFloat
                pane=pane
                phase=Signal::from(phase)
                relay=relay
                cover=cover
                panel_side=Signal::from(side)
            />
        }
    });
    two_frames().await;
    let within = |selector: &str| root.query_selector(selector).unwrap().unwrap();
    let bubble = within(".murmure-call-float");
    let raise = async |target: &web_sys::Element, kind: &str| {
        let init = web_sys::PointerEventInit::new();
        init.set_bubbles(true);
        init.set_pointer_type("mouse");
        init.set_client_x(200);
        init.set_client_y(100);
        let event = web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap();
        target.dispatch_event(&event).unwrap();
        two_frames().await;
    };
    raise(&bubble, "pointermove").await;
    assert_eq!(bubble.get_attribute("data-dragging"), None);
    raise(&within(".murmure-float-grip"), "pointerdown").await;
    raise(&bubble, "pointermove").await;
    assert_eq!(
        bubble.get_attribute("data-dragging").as_deref(),
        Some("true")
    );
    assert_eq!(computed(&bubble, "left"), "80px");
    assert_eq!(computed(&bubble, "top"), "82px");
    raise(&bubble, "pointerup").await;
    assert_eq!(bubble.get_attribute("data-dragging"), None);
    assert_eq!(
        bubble.get_attribute("data-corner").as_deref(),
        Some("top-left")
    );
    crate::call::where_from().set(None);
    drop(handle);
    root.remove();
}

/// `MURMURE-852`: a phone banner names the presenter with no word after the name.
#[wasm_bindgen_test]
async fn a_phone_banner_reads_no_presenting() {
    use super::call_bar::FollowBanner;
    use ambre_client_core::cover::Cover;
    use ambre_murmure::ui::call_float::Following;
    let acme = Acme::new();
    let frame = acme.frame_at(390).await;
    let (alice, members) = alice_and_bob(&acme);
    frame.absorb(members).await;
    let root = frame.inner.create_element("div").unwrap();
    frame.inner.body().unwrap().append_child(&root).unwrap();
    let cover = RwSignal::new(Cover::default());
    let relay = frame.relay;
    let handle = mount_to(root.clone().unchecked_into(), move || {
        view! { <FollowBanner relay=relay cover=cover /> }
    });
    let following = crate::call_stage::following();
    following.set(Following::Presenter(alice));
    two_frames().await;
    let presenting = root
        .query_selector(".murmure-follow-presenting")
        .unwrap()
        .expect("the banner holds the word");
    assert_eq!(computed(&presenting, "display"), "none");
    following.set(Following::Free);
    drop(handle);
    root.remove();
}

/// `MURMURE-797`, `MURMURE-798`, `MURMURE-799`: while the member follows a presenter, the
/// banner names the presenter in the mention ink. Its face reads the identity colour of the
/// presenter, and it publishes the box it covers. A press on `Stop following` follows nobody:
/// the banner leaves and covers nothing.
#[wasm_bindgen_test]
async fn the_follow_banner_names_the_presenter_until_stop_following() {
    use super::call_bar::FollowBanner;
    use ambre_client_core::cover::{Cover, Covered, Surface};
    use ambre_murmure::ui::call_float::Following;
    let acme = Acme::new();
    let frame = acme.frame().await;
    let (alice, members) = alice_and_bob(&acme);
    frame.absorb(members).await;
    let root = frame.inner.create_element("div").unwrap();
    frame.inner.body().unwrap().append_child(&root).unwrap();
    let cover = RwSignal::new(Cover::default());
    let relay = frame.relay;
    let handle = mount_to(root.clone().unchecked_into(), move || {
        view! { <FollowBanner relay=relay cover=cover /> }
    });
    two_frames().await;
    let banner = || root.query_selector(".murmure-follow").unwrap();
    assert!(
        banner().is_none(),
        "a member who follows nobody reads no banner"
    );
    let following = crate::call_stage::following();
    following.set(Following::Presenter(alice));
    two_frames().await;
    let shown = banner().expect("the banner shows");
    assert_eq!(
        shown.text_content().as_deref(),
        Some("AMYou are following Alice \u{b7} presentingStop following")
    );
    // A wider window reads the word after the name (`MURMURE-852`).
    let presenting = root
        .query_selector(".murmure-follow-presenting")
        .unwrap()
        .unwrap();
    assert_eq!(computed(&presenting, "display"), "inline");
    assert_eq!(
        computed(&shown, "background-color"),
        resolved(&frame.inner, "var(--mention)")
    );
    let face = root
        .query_selector(".murmure-follow-face")
        .unwrap()
        .unwrap();
    assert_eq!(
        computed(&face, "background-color"),
        resolved(&frame.inner, &ambre_draw::peer_rgb(&alice).to_string())
    );
    let rect = shown.get_bounding_client_rect();
    let near = |a: ambre_core::Px<ambre_core::Css>, b: f64| (f64::from(a.get()) - b).abs() < 0.5;
    match cover.get_untracked().of(Surface::FollowBanner) {
        Some(Covered::Fixed(at)) => {
            assert!(near(at.top_left.x, rect.left()) && near(at.bottom_right.y, rect.bottom()));
        }
        other => panic!("the banner publishes its box: {other:?}"),
    }
    let before = frame.sent.get_untracked().len();
    let stop: web_sys::HtmlElement = root
        .query_selector(".murmure-follow-stop")
        .unwrap()
        .unwrap()
        .unchecked_into();
    stop.click();
    two_frames().await;
    assert_eq!(following.get_untracked(), Following::Free);
    assert!(banner().is_none(), "stop following removes the banner");
    assert_eq!(cover.get_untracked().of(Surface::FollowBanner), None);
    assert_eq!(
        frame.sent.get_untracked().len(),
        before,
        "stop sends nothing"
    );
    drop(handle);
}

/// Wait for the page to lay out and paint twice, so a surface has measured
/// itself.
async fn two_frames() {
    leptos::task::tick().await;
    for _ in 0..2 {
        let next = js_sys::Promise::new(&mut |resolve, _| {
            web_sys::window()
                .unwrap()
                .request_animation_frame(&resolve)
                .unwrap();
        });
        wasm_bindgen_futures::JsFuture::from(next).await.unwrap();
    }
}

/// `MURMURE-698`, `CHROME-171`: the call bubble publishes the box it covers.
/// It measures the box again once a drag rests it in another corner, and
/// clears it when it leaves.
#[wasm_bindgen_test]
async fn the_call_bubble_publishes_its_box_and_clears_it_when_it_leaves() {
    use super::call_bar::CallFloat;
    use ambre_client_core::cover::{Cover, Covered, Surface};
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    let acme = Acme::new();
    let frame = Frame::with(1025, MurmureRelay::new()).await;
    frame.absorb(acme.members(&[])).await;
    frame.absorb(acme.catalogue()).await;
    frame.relay.pane.set(MurmurePane::channel(acme.board));
    let root = frame.inner.create_element("div").unwrap();
    frame.inner.body().unwrap().append_child(&root).unwrap();
    let phase = RwSignal::new(CallPhase::InCall(Microphone::Live));
    let cover = RwSignal::new(Cover::default());
    let (pane, relay) = (frame.relay.pane, frame.relay);
    crate::call::where_from().set(Some((acme.sales, crate::host::now())));
    let handle = mount_to(root.clone().unchecked_into(), move || {
        view! { <CallFloat pane=pane phase=Signal::from(phase) relay=relay cover=cover /> }
    });
    two_frames().await;
    let float = root.query_selector(".murmure-call-float").unwrap().unwrap();
    let published = || match cover.get_untracked().of(Surface::CallBubble) {
        Some(Covered::Fixed(at)) => Some(at),
        _ => None,
    };
    let near = |a: ambre_core::Px<ambre_core::Css>, b: f64| (f64::from(a.get()) - b).abs() < 0.5;
    let rect = float.get_bounding_client_rect();
    let at = published().expect("the bubble publishes its box");
    assert!(near(at.top_left.x, rect.left()) && near(at.bottom_right.y, rect.bottom()));

    // A drag that ends at the top-left corner rests the bubble there.
    let grip = root.query_selector(".murmure-float-grip").unwrap().unwrap();
    let pointer = |kind: &str, x: i32, y: i32| {
        let init = web_sys::PointerEventInit::new();
        init.set_pointer_type("mouse");
        init.set_bubbles(true);
        init.set_client_x(x);
        init.set_client_y(y);
        web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap()
    };
    grip.dispatch_event(&pointer("pointerdown", 900, 500))
        .unwrap();
    float.dispatch_event(&pointer("pointerup", 10, 10)).unwrap();
    two_frames().await;
    let moved = float.get_bounding_client_rect();
    assert!(moved.top() < rect.top(), "the bubble rests at the top");
    let at = published().expect("the bubble keeps its box");
    assert!(near(at.top_left.y, moved.top()) && near(at.top_left.x, moved.left()));

    // The way back shows the channel of the call, and the bubble leaves.
    let grip: web_sys::HtmlElement = grip.unchecked_into();
    grip.click();
    two_frames().await;
    assert!(
        root.query_selector(".murmure-call-float")
            .unwrap()
            .is_none()
    );
    assert_eq!(published(), None, "a bubble that leaves covers nothing");
    crate::call::where_from().set(None);
    drop(handle);
}

/// `MURMURE-699`: the bubble publishes the box of its mini video once a press on its faces opens
/// it. The faces are a button with its name and its pressed state (`MURMURE-693`). Over a
/// picture, the mini box is the topmost element at its centre and paints nothing, so the canvas
/// below shows through. The way back clears the box. Under the phone width, the pill publishes
/// no mini video.
#[wasm_bindgen_test]
async fn the_bubble_publishes_the_box_of_its_mini_video() {
    use super::call_bar::CallFloat;
    use crate::call_stage::{MiniShows, mini, mini_box, mini_shows};
    use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
    use ambre_murmure::ui::call_float::{Mini, MiniBox};
    let acme = Acme::new();
    for width in [1025, 390] {
        let frame = Frame::with(width, MurmureRelay::new()).await;
        frame.absorb(acme.members(&[])).await;
        frame.absorb(acme.catalogue()).await;
        frame.relay.pane.set(MurmurePane::channel(acme.board));
        let root = frame.inner.create_element("div").unwrap();
        frame.inner.body().unwrap().append_child(&root).unwrap();
        let phase = RwSignal::new(CallPhase::InCall(Microphone::Live));
        let (pane, relay) = (frame.relay.pane, frame.relay);
        let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
        crate::call::where_from().set(Some((acme.sales, crate::host::now())));
        mini().set(Mini::Folded);
        mini_shows().set(MiniShows::Faces);
        let handle = mount_to(root.clone().unchecked_into(), move || {
            view! { <CallFloat pane=pane phase=Signal::from(phase) relay=relay cover=cover /> }
        });
        leptos::task::tick().await;
        two_frames().await;
        let within = |selector: &str| root.query_selector(selector).unwrap();
        let rect_of = |selector: &str| {
            let r = within(selector).expect(selector).get_bounding_client_rect();
            ambre_draw::Rect::new(r.left(), r.top(), r.right(), r.bottom())
        };
        assert_eq!(
            mini_box(),
            None,
            "{width}: a folded bubble shows no mini video"
        );
        let faces: web_sys::HtmlElement = within(".murmure-float-faces").unwrap().unchecked_into();
        assert_eq!(faces.tag_name(), "BUTTON");
        assert_eq!(
            faces.get_attribute("aria-label").as_deref(),
            Some("Show the video of the call")
        );
        assert_eq!(
            faces.get_attribute("aria-pressed").as_deref(),
            Some("false")
        );
        faces.focus().unwrap();
        assert!(frame.inner.active_element().is_some_and(|e| e == *faces));
        faces.click();
        leptos::task::tick().await;
        two_frames().await;
        assert_eq!(faces.get_attribute("aria-pressed").as_deref(), Some("true"));
        assert_eq!(
            faces.get_attribute("aria-label").as_deref(),
            Some("Hide the video of the call")
        );
        if width > 599 {
            let bubble = rect_of(".murmure-call-float");
            let placed = rect_of(".murmure-float-mini");
            assert_eq!(mini_box(), MiniBox::on_page(placed));
            assert_eq!(bubble.intersect(placed), placed, "inside the bubble");
            // A picture arrives: the box paints nothing, and no control covers it.
            mini_shows().set(MiniShows::Video);
            leptos::task::tick().await;
            let float = within(".murmure-call-float").unwrap();
            assert_eq!(float.get_attribute("data-mini").as_deref(), Some("video"));
            let view = frame.inner.default_view().unwrap();
            let background = |el: &web_sys::Element| {
                view.get_computed_style(el)
                    .unwrap()
                    .unwrap()
                    .get_property_value("background-color")
                    .unwrap()
            };
            let mini_el = within(".murmure-float-mini").unwrap();
            assert_eq!(background(&float), "rgba(0, 0, 0, 0)");
            assert_eq!(background(&mini_el), "rgba(0, 0, 0, 0)");
            assert!(within(".murmure-float-mini-none").is_none());
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a coordinate of the frame fits an f32"
            )]
            let at = |x: f64, y: f64| frame.inner.element_from_point(x as f32, y as f32);
            let c = placed.center();
            for (x, y) in [
                (c.x, c.y),
                (placed.x0 + 2.0, placed.y0 + 2.0),
                (placed.x1 - 2.0, placed.y1 - 2.0),
            ] {
                let top = at(x, y);
                assert_eq!(
                    top.as_ref(),
                    Some(&mini_el),
                    "the mini box is topmost at ({x}, {y}), not {:?}",
                    top.as_ref().map(web_sys::Element::class_name)
                );
            }
        } else {
            assert_eq!(mini_box(), None, "the pill shows no video");
        }
        let grip: web_sys::HtmlElement = within(".murmure-float-grip").unwrap().unchecked_into();
        grip.click();
        leptos::task::tick().await;
        two_frames().await;
        assert_eq!(mini_box(), None, "{width}: the channel of the call in view");
        crate::call::where_from().set(None);
        mini().set(Mini::Folded);
        mini_shows().set(MiniShows::Faces);
        drop(handle);
    }
}

/// Acme, its `general` shown, with the topic `Mockups and reviews` in its catalogue.
async fn acme_with_a_topic(acme: &Acme, width: u32) -> Frame {
    let frame = acme.frame_at(width).await;
    let UiEvent::Space {
        space_id,
        event:
            SpaceEvent::Catalogue {
                name,
                role,
                categories,
                mut channels,
                mark,
            },
    } = acme.catalogue()
    else {
        panic!("the catalogue of Acme");
    };
    for entry in &mut channels {
        if entry.channel_id == acme.general {
            entry.topic = Some(
                ambre_core::Validated::<ambre_bus::ChannelTopic>::parse("Mockups and reviews")
                    .unwrap(),
            );
        }
    }
    let event = UiEvent::Space {
        space_id,
        event: SpaceEvent::Catalogue {
            name,
            role,
            categories,
            channels,
            mark,
        },
    };
    assert!(frame.absorb(event).await.is_empty());
    frame.select("general").await;
    frame
}

impl Frame {
    /// The button `selector` names: its accessible name, once it took the focus.
    fn named_button(&self, selector: &str) -> String {
        let button: web_sys::HtmlElement = self
            .query(selector)
            .unwrap_or_else(|| panic!("{selector} is on screen"))
            .dyn_into()
            .unwrap();
        assert_eq!(button.tag_name(), "BUTTON", "{selector}");
        button.focus().unwrap();
        assert_eq!(
            self.inner.active_element().as_ref(),
            Some(button.unchecked_ref::<web_sys::Element>()),
            "{selector} takes the focus"
        );
        button.get_attribute("aria-label").unwrap_or_default()
    }

    /// The colour the token `name` of the sheet resolves to on the root.
    fn token(&self, name: &str) -> String {
        let probe = self.inner.create_element("span").unwrap();
        probe
            .set_attribute("style", &format!("color:var({name})"))
            .unwrap();
        self.inner.body().unwrap().append_child(&probe).unwrap();
        let view = self.inner.default_view().unwrap();
        let color = view
            .get_computed_style(&probe)
            .unwrap()
            .unwrap()
            .get_property_value("color")
            .unwrap();
        probe.remove();
        color
    }
}

/// The channel header of the mockup (`MURMURE-777`, `MURMURE-778`, `MURMURE-782`,
/// `MURMURE-784`, `MURMURE-786`). It reads `#` and the name in bold, then the topic in a
/// muted ink, on the ground of the page. The members and the search close it, each a named
/// button that takes the focus. Beside the sidebar of a tablet or a desktop a channel shows no
/// back control, and a thread keeps one.
#[wasm_bindgen_test]
async fn the_channel_header_reads_the_name_the_topic_and_its_controls() {
    let acme = Acme::new();
    let frame = acme_with_a_topic(&acme, 1025).await;
    let header = ".ambre-commandbar > .murmure-channel-header";
    let glyph = format!("{header} .murmure-channel-title > .murmure-entry-icon");
    assert_eq!(
        attribute(&frame, &glyph, "data-kind").as_deref(),
        Some("public")
    );
    assert_eq!(
        frame.texts(&format!("{header} .murmure-channel-name")),
        ["general"]
    );
    assert_eq!(
        frame.style_of(".murmure-channel-title", "font-weight"),
        "700"
    );
    assert_eq!(
        frame.texts(".murmure-channel-topic"),
        ["Mockups and reviews"]
    );
    assert_eq!(
        frame.style_of(".murmure-channel-topic", "color"),
        frame.token("--text-dim")
    );
    assert_eq!(
        frame.style_of(".ambre-commandbar", "background-color"),
        frame.token("--surface"),
        "the ground of the page"
    );
    // The controls close the header, the search last.
    let tools = frame.query(".murmure-channel-tools").unwrap();
    let last = tools.last_element_child().unwrap();
    assert!(
        last.class_list().contains("murmure-search-toggle"),
        "{}",
        last.outer_html()
    );
    let members = last.previous_element_sibling().unwrap();
    assert!(members.class_list().contains("murmure-members-toggle"));
    assert_eq!(frame.named_button(".murmure-members-toggle"), "Members");
    assert_eq!(
        frame.named_button(".murmure-search-toggle"),
        "Search messages"
    );
    assert_eq!(
        frame.style_of(".murmure-back", "display"),
        "none",
        "a desktop channel"
    );

    // A private channel and a direct message read no topic, and a direct message no `#`.
    frame.pane.set(MurmurePane::channel(acme.board));
    leptos::task::tick().await;
    assert!(frame.query(".murmure-channel-topic").is_none());
    assert!(
        frame
            .query(".murmure-channel-title > .murmure-entry-icon")
            .is_some()
    );
    frame.pane.set(MurmurePane::channel(acme.direct));
    leptos::task::tick().await;
    assert!(
        frame
            .query(".murmure-channel-title > .murmure-entry-icon")
            .is_none(),
        "a direct message"
    );

    let frame = Frame::new(600, thread()).await;
    assert_ne!(
        frame.style_of(".murmure-back", "display"),
        "none",
        "a thread in place of its channel"
    );
    assert_eq!(frame.named_button(".murmure-back"), "Back");
}

/// A desktop docks an open thread beside its channel, so the header of the channel shows no
/// back control at 1025 or 1440 pixels (`MURMURE-786`). A window narrowed under the desktop
/// width brings it back, and a wider one takes it away again.
#[wasm_bindgen_test]
async fn a_desktop_thread_leaves_the_channel_header_with_no_back() {
    for width in [1025, 1440] {
        let frame = Frame::new(width, thread()).await;
        assert!(
            frame.query(".murmure-back").is_none(),
            "a thread docked at {width} px"
        );
    }
    let frame = Frame::new(1440, thread()).await;
    let resize = |width: u32| {
        frame
            .frame
            .set_attribute(
                "style",
                &format!("width:{width}px;height:{HEIGHT}px;border:0"),
            )
            .unwrap();
        let _ = frame.frame.offset_width();
        frame
            .frame
            .content_window()
            .unwrap()
            .dispatch_event(&web_sys::Event::new("resize").unwrap())
            .unwrap();
    };
    resize(800);
    leptos::task::tick().await;
    assert!(frame.query(".murmure-back").is_some(), "a tablet thread");
    resize(1440);
    leptos::task::tick().await;
    assert!(frame.query(".murmure-back").is_none(), "docked again");
}

/// The header of the thread pane over the desktop width (`MURMURE-804`, `MURMURE-805`,
/// `MURMURE-803`). It reads `Thread` in bold, then a middle dot and `#name` in the faint ink,
/// over the canvas of the thread. Its close is a named button that takes the focus, and shows
/// the channel at the root. It sends nothing. Below the desktop width the pane shows no header.
#[wasm_bindgen_test]
async fn the_thread_pane_names_its_channel_and_closes_to_the_root() {
    let pane = thread();
    let MurmurePane::Thread { channel, root } = pane else {
        panic!("a thread pane")
    };
    let frame = Frame::new(1025, pane).await;
    let header = ".ambre-panel > .murmure-thread-header";
    assert_eq!(
        frame.texts(&format!("{header} .murmure-thread-title")),
        ["Thread\u{b7} #general"]
    );
    assert_eq!(
        frame.style_of(".murmure-thread-title", "font-weight"),
        "700"
    );
    assert_eq!(
        frame.style_of(".murmure-thread-channel", "color"),
        frame.token("--text-faint")
    );
    let rect = |selector: &str| frame.query(selector).unwrap().get_bounding_client_rect();
    let canvas = format!("#{}", crate::host::THREAD_CANVAS);
    assert!((rect(header).height() - 52.0).abs() < 0.5);
    assert!(
        rect(header).bottom() <= rect(&canvas).top() + 0.5,
        "over the canvas"
    );
    assert_eq!(
        frame.named_button(".murmure-thread-close"),
        "Close the thread"
    );
    let before = frame.sent.get_untracked().len();
    frame.click(".murmure-thread-close").await;
    assert_eq!(
        frame.pane.get_untracked(),
        MurmurePane::Channel {
            channel,
            at: Some(root)
        }
    );
    assert_eq!(frame.sent.get_untracked().len(), before, "nothing is sent");
    let tablet = Frame::new(1024, thread()).await;
    assert_eq!(tablet.style_of(".murmure-thread-header", "display"), "none");
}

/// The controls of the thread's composer (`MURMURE-802`). Attach, emoji, mention and send sit
/// at the right end of its frame, as the channel's row lays them. Each is a named button.
/// Attach clicks the thread's own file field, emoji opens the picker of the thread's composer,
/// and mention and send reach the thread's region alone. No press sends a command.
#[wasm_bindgen_test]
async fn the_thread_composer_lays_attach_emoji_mention_and_send() {
    use ambre_murmure::Region;
    use ambre_murmure::ui::composer::BarPress;
    let frame = Frame::new(1025, thread()).await;
    let before = frame.sent.get_untracked().len();
    let bar = frame
        .query(".ambre-panel .murmure-composer-bar[data-region=\"thread\"]")
        .expect("the controls of the thread");
    let order: Vec<String> = (0..bar.children().length())
        .filter_map(|i| bar.children().item(i))
        .filter(|el| el.tag_name() == "BUTTON")
        .map(|el| el.get_attribute("aria-label").unwrap_or_default())
        .collect();
    assert_eq!(
        order,
        [
            "Attach a file",
            "Insert an emoji",
            "Mention someone",
            "Send"
        ]
    );
    let field = bar
        .query_selector(".murmure-composer-files")
        .unwrap()
        .expect("the thread's own file field");
    assert_eq!(field.get_attribute("type").as_deref(), Some("file"));
    let rect = |el: &web_sys::Element| el.get_bounding_client_rect();
    let cell = rect(&frame.query(".murmure-thread-body").unwrap());
    let send = rect(
        &bar.query_selector(".murmure-composer-send")
            .unwrap()
            .unwrap(),
    );
    assert!((cell.right() - send.right() - 27.0).abs() < 0.5);
    assert!((cell.bottom() - send.bottom() - 22.0).abs() < 0.5);
    let press = |control: &str| {
        let el: web_sys::HtmlElement = bar
            .query_selector(&format!(".murmure-composer-{control}"))
            .unwrap()
            .unwrap()
            .dyn_into()
            .unwrap();
        el.click();
    };
    // Attach clicks the thread's file field, whose dialog this test keeps shut.
    let clicks = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let counted = std::rc::Rc::clone(&clicks);
    let listener = leptos::wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(
        move |ev: web_sys::Event| {
            ev.prevent_default();
            counted.set(counted.get() + 1);
        },
    );
    field
        .add_event_listener_with_callback("click", listener.as_ref().unchecked_ref())
        .unwrap();
    press("attach");
    leptos::task::tick().await;
    assert_eq!(clicks.get(), 1, "the picker opens");
    field
        .remove_event_listener_with_callback("click", listener.as_ref().unchecked_ref())
        .unwrap();
    press("emoji");
    leptos::task::tick().await;
    assert!(matches!(
        frame.relay.picking.get_untracked(),
        Some(ambre_murmure::ui::commands::Picking::Composer {
            region: Region::Thread
        })
    ));
    frame.relay.picking.set(None);
    press("mention");
    leptos::task::tick().await;
    assert_eq!(
        frame.relay.take_bar(Region::Channel),
        None,
        "the thread's alone"
    );
    assert_eq!(
        frame.relay.take_bar(Region::Thread),
        Some(BarPress::Mention)
    );
    press("send");
    leptos::task::tick().await;
    assert_eq!(frame.relay.take_bar(Region::Thread), Some(BarPress::Send));
    assert_eq!(
        frame.sent.get_untracked().len(),
        before,
        "the region sends, the bar never"
    );
}

/// A call runs in the shown channel, and the page is in none. The header shows the join in
/// place of the call button: a green pill, `Join` and the count (`MURMURE-779`). Under the
/// phone width the header keeps the back control, the name, the pill with its count alone and
/// the members (`MURMURE-785`). The call that ends gives the button back.
#[wasm_bindgen_test]
async fn a_live_call_offers_a_join_that_counts_its_members() {
    let acme = Acme::new();
    for width in [1025, 390] {
        let frame = acme_with_a_topic(&acme, width).await;
        let call = Id::<ambre_core::id::Call>::mint();
        let answer = |members| UiEvent::Channel {
            channel_id: acme.general,
            event: ambre_murmure::message::MurmureEvent::CallMembers { call, members },
        };
        assert!(frame.query(".murmure-call-start").is_some(), "no call yet");
        let seated = (0..3).map(|_| Id::<User>::mint()).collect();
        frame
            .absorb(answer(ambre_bus::CallMembers::Live(seated)))
            .await;
        assert!(frame.query(".murmure-call-start").is_none(), "{width}");
        assert_eq!(
            frame.named_button(".murmure-call-join"),
            "Join the call, 3 in it"
        );
        assert_eq!(frame.texts(".murmure-call-join-count"), ["3"]);
        assert_eq!(
            frame.style_of(".murmure-call-join", "background-color"),
            frame.token("--success")
        );
        let word = frame.style_of(".murmure-call-join-word", "display");
        if width == 1025 {
            assert_ne!(word, "none");
            assert_eq!(frame.texts(".murmure-call-join-word"), ["Join \u{b7}"]);
        } else {
            assert_eq!(word, "none", "the phone keeps the count");
            for gone in [
                ".murmure-channel-topic",
                ".murmure-search-toggle",
                ".murmure-notify-toggle",
                ".murmure-hide-toggle",
                ".murmure-pins-control",
            ] {
                assert_eq!(frame.style_of(gone, "display"), "none", "{gone}");
            }
            for kept in [
                ".murmure-back",
                ".murmure-channel-name",
                ".murmure-members-toggle",
            ] {
                assert_ne!(frame.style_of(kept, "display"), "none", "{kept}");
            }
        }
        frame.absorb(answer(ambre_bus::CallMembers::Gone)).await;
        assert!(frame.query(".murmure-call-join").is_none());
        assert!(frame.query(".murmure-call-start").is_some());
    }
}

/// `MURMURE-1004`: a name longer than its room ends on an ellipsis. The list never scrolls
/// sideways, and the header of a phone keeps the chevron and every control in its width.
#[wasm_bindgen_test]
async fn a_long_name_is_cut_in_the_list_and_in_the_header_of_a_phone() {
    let acme = Acme::new();
    let long = "website-launch-press-kit-photos-texts-and-translations";
    for width in [1025, 390] {
        let frame = acme_with_a_topic(&acme, width).await;
        let mut catalogue = acme.catalogue();
        if let UiEvent::Space {
            event: SpaceEvent::Catalogue { channels, .. },
            ..
        } = &mut catalogue
        {
            for entry in channels {
                entry.name = name(long);
            }
        }
        frame.absorb(catalogue).await;
        let rect = |selector: &str| frame.query(selector).unwrap().get_bounding_client_rect();
        if width == 1025 {
            let list = frame.query(".murmure-channel-list").unwrap();
            assert_eq!(
                list.scroll_width(),
                list.client_width(),
                "no sideways scroll"
            );
            let entry = rect(".murmure-entry[aria-current=\"page\"]");
            assert!(entry.right() <= rect(".murmure-channel-list").right());
        } else {
            let title = frame
                .query(".murmure-channel-header .murmure-channel-name")
                .unwrap();
            assert!(
                title.scroll_width() > title.client_width(),
                "the name is cut"
            );
            let chevron = rect(".murmure-channel-menu-toggle .murmure-i-chevron");
            assert!(chevron.right() <= rect(".murmure-channel-title").right() + 0.5);
            assert!(rect(".murmure-members-toggle").right() <= 390.0);
        }
    }
}

/// The search control opens the search box of the command bar, and a second press closes it
/// (`MURMURE-783`). Neither press sends a command, so no read cursor moves (`MURMURE-794`).
#[wasm_bindgen_test]
async fn the_search_control_opens_the_box_and_closes_it() {
    let acme = Acme::new();
    let frame = acme_with_a_topic(&acme, 1025).await;
    let before = frame.sent.get_untracked().len();
    let expanded = || attribute(&frame, ".murmure-search-toggle", "aria-expanded");
    assert_eq!(expanded().as_deref(), Some("false"));
    assert!(frame.query(".murmure-search").is_none());
    frame.click(".murmure-search-toggle").await;
    assert!(
        frame.query(".murmure-search-field").is_some(),
        "the box opens"
    );
    assert_eq!(expanded().as_deref(), Some("true"));
    frame.click(".murmure-search-toggle").await;
    assert!(frame.query(".murmure-search").is_none(), "the box closes");
    assert_eq!(expanded().as_deref(), Some("false"));
    assert_eq!(frame.sent.get_untracked().len(), before, "nothing is sent");
}

/// A send the storage cap refused lays its banner over the composer of the
/// channel, where the view leaves it room. It names whose storage is full,
/// with Free space for the user's own. Send reads Retry until a send leaves
/// the channel (`MURMURE-863`).
#[wasm_bindgen_test]
async fn a_send_the_cap_refused_lays_its_banner_and_send_reads_retry() {
    let acme = Acme::new();
    let frame = acme_with_a_topic(&acme, 1025).await;
    let channel = frame
        .pane
        .get_untracked()
        .shown_channel()
        .expect("a channel");
    frame
        .absorb(UiEvent::Channel {
            channel_id: channel,
            event: ambre_murmure::message::MurmureEvent::SendCapped {
                document: Id::<ambre_core::id::Document>::mint(),
                retracted: Vec::new(),
                held: ambre_murmure::message::HeldSend::joined(&[]),
            },
        })
        .await;
    frame
        .relay
        .cap_band
        .set(ambre_core::Px::<ambre_core::View>::new(90.0));
    leptos::task::tick().await;
    let line = frame.query(".murmure-capline").expect("the banner");
    assert_eq!(line.get_attribute("role").as_deref(), Some("alert"));
    assert_eq!(
        frame.texts(".murmure-capline-words"),
        ["Not sent: your storage is full. Delete a document you own, then empty the trash."]
    );
    assert_eq!(frame.texts(".murmure-capline-act"), ["Free space"]);
    let rect = |selector: &str| frame.query(selector).unwrap().get_bounding_client_rect();
    let room = rect(".ambre-content").bottom() - rect(".murmure-capline").bottom();
    assert!(
        (room - 96.0).abs() < 0.5,
        "the banner ends over the frame, {room}"
    );
    let send = frame.query(".murmure-composer-send").expect("send");
    assert_eq!(
        send.get_attribute("aria-label").as_deref(),
        Some("Send again")
    );
    assert_eq!(
        frame.texts(".murmure-composer-send .murmure-retry"),
        ["Retry"]
    );
    assert!(rect(".murmure-retry").width() > 0.0, "Retry shows");

    frame.relay.cap_sent(channel);
    leptos::task::tick().await;
    assert!(frame.query(".murmure-capline").is_none());
    assert_eq!(send.get_attribute("aria-label").as_deref(), Some("Send"));
    assert_eq!(rect(".murmure-retry").width(), 0.0, "Retry hides");
}

/// The controls of the channel's composer (`MURMURE-788`, `MURMURE-789`, `MURMURE-790`,
/// `MURMURE-791`, `MURMURE-795`). Attach, emoji and mention come first, then send at the right
/// end. Each is a named button that takes the focus. Attach opens the file picker, emoji the emoji picker
/// of the channel's composer, and mention and send reach the channel's region. No press sends
/// a command. The channel list shows no control.
#[wasm_bindgen_test]
async fn the_composer_controls_name_themselves_and_reach_their_pickers() {
    use ambre_murmure::Region;
    use ambre_murmure::ui::composer::BarPress;
    let acme = Acme::new();
    let frame = acme_with_a_topic(&acme, 1025).await;
    let before = frame.sent.get_untracked().len();
    let bar = frame.query(".murmure-composer-bar").expect("the controls");
    let order: Vec<String> = (0..bar.children().length())
        .filter_map(|i| bar.children().item(i))
        .filter(|el| el.tag_name() == "BUTTON")
        .map(|el| el.get_attribute("aria-label").unwrap_or_default())
        .collect();
    assert_eq!(
        order,
        [
            "Attach a file",
            "Insert an emoji",
            "Mention someone",
            "Send"
        ]
    );
    for control in ["attach", "emoji", "mention", "send"] {
        frame.named_button(&format!(".murmure-composer-{control}"));
    }
    // Send sits at the right end of the frame, the others at its left.
    let rect = |selector: &str| frame.query(selector).unwrap().get_bounding_client_rect();
    let content = rect(".ambre-content");
    assert!((content.right() - rect(".murmure-composer-send").right() - 27.0).abs() < 0.5);
    assert!((rect(".murmure-composer-attach").left() - content.left() - 29.0).abs() < 0.5);
    assert!((content.bottom() - rect(".murmure-composer-send").bottom() - 22.0).abs() < 0.5);
    // A phone narrows the margins of the frame, and the controls follow them.
    let phone = acme_with_a_topic(&acme, 390).await;
    let rect_in = |selector: &str| phone.query(selector).unwrap().get_bounding_client_rect();
    let screen = rect_in(".ambre-content");
    assert!((screen.right() - rect_in(".murmure-composer-send").right() - 21.0).abs() < 0.5);
    assert!((rect_in(".murmure-composer-attach").left() - screen.left() - 23.0).abs() < 0.5);
    assert!((screen.bottom() - rect_in(".murmure-composer-send").bottom() - 26.0).abs() < 0.5);
    drop(phone);

    // Attach clicks the file field, whose dialog this test keeps shut.
    let clicks = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let counted = std::rc::Rc::clone(&clicks);
    let listener = leptos::wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(
        move |ev: web_sys::Event| {
            ev.prevent_default();
            counted.set(counted.get() + 1);
        },
    );
    let field = frame
        .query(".murmure-composer-files")
        .expect("the file field");
    field
        .add_event_listener_with_callback("click", listener.as_ref().unchecked_ref())
        .unwrap();
    assert_eq!(field.get_attribute("type").as_deref(), Some("file"));
    frame.click(".murmure-composer-attach").await;
    assert_eq!(clicks.get(), 1, "the picker opens");
    field
        .remove_event_listener_with_callback("click", listener.as_ref().unchecked_ref())
        .unwrap();

    frame.click(".murmure-composer-emoji").await;
    assert!(matches!(
        frame.relay.picking.get_untracked(),
        Some(ambre_murmure::ui::commands::Picking::Composer {
            region: Region::Channel
        })
    ));
    frame.relay.picking.set(None);
    frame.click(".murmure-composer-mention").await;
    assert_eq!(
        frame.relay.take_bar(Region::Thread),
        None,
        "the channel's alone"
    );
    assert_eq!(
        frame.relay.take_bar(Region::Channel),
        Some(BarPress::Mention)
    );
    frame.click(".murmure-composer-send").await;
    assert_eq!(frame.relay.take_bar(Region::Channel), Some(BarPress::Send));
    assert_eq!(
        frame.sent.get_untracked().len(),
        before,
        "the region sends, the bar never"
    );

    frame.pane.set(MurmurePane::ChannelList);
    leptos::task::tick().await;
    assert!(frame.query(".murmure-composer-bar").is_none());
}

/// A file picked by attach reaches the channel's region as a dropped file does (`MURMURE-790`).
#[wasm_bindgen_test]
async fn a_file_picked_by_attach_joins_the_files_of_the_draft() {
    let acme = Acme::new();
    let frame = acme_with_a_topic(&acme, 1025).await;
    let field: web_sys::HtmlInputElement = frame
        .query(".murmure-composer-files")
        .unwrap()
        .dyn_into()
        .unwrap();
    let parts = js_sys::Array::of1(&"abc".into());
    let file = web_sys::File::new_with_str_sequence(&parts, "notes.txt").unwrap();
    let picked = web_sys::DataTransfer::new().unwrap();
    // The list of items is no binding of this build: the call goes through its object.
    let items = js_sys::Reflect::get(&picked, &"items".into()).unwrap();
    let add: js_sys::Function = js_sys::Reflect::get(&items, &"add".into())
        .unwrap()
        .unchecked_into();
    add.call1(&items, &file).unwrap();
    field.set_files(picked.files().as_ref());
    field
        .dispatch_event(&web_sys::Event::new("change").unwrap())
        .unwrap();
    // The page reads the bytes before it hands the file over.
    let mut taken = Vec::new();
    for _ in 0..50 {
        taken = frame.relay.take_files(ambre_murmure::Region::Channel);
        if !taken.is_empty() {
            break;
        }
        two_frames().await;
    }
    let [(_, file)] = taken.as_slice() else {
        panic!("one file: {}", taken.len());
    };
    assert_eq!(file.name, "notes.txt");
    assert!(matches!(&file.data, Ok(data) if data.len().get() == 3));
    assert_eq!(field.value(), "", "the field forgets it");
}

/// A file picked by the attach of the thread's composer reaches the thread's region, and the
/// channel's region takes none of it (`MURMURE-856`).
#[wasm_bindgen_test]
async fn a_file_picked_by_the_threads_attach_joins_the_threads_draft() {
    use ambre_murmure::Region;
    let frame = Frame::new(1025, thread()).await;
    let field: web_sys::HtmlInputElement = frame
        .query(".ambre-panel .murmure-composer-bar[data-region=\"thread\"] .murmure-composer-files")
        .expect("the thread's file field")
        .dyn_into()
        .unwrap();
    let parts = js_sys::Array::of1(&"abc".into());
    let file = web_sys::File::new_with_str_sequence(&parts, "notes.txt").unwrap();
    let picked = web_sys::DataTransfer::new().unwrap();
    // The list of items is no binding of this build: the call goes through its object.
    let items = js_sys::Reflect::get(&picked, &"items".into()).unwrap();
    let add: js_sys::Function = js_sys::Reflect::get(&items, &"add".into())
        .unwrap()
        .unchecked_into();
    add.call1(&items, &file).unwrap();
    field.set_files(picked.files().as_ref());
    field
        .dispatch_event(&web_sys::Event::new("change").unwrap())
        .unwrap();
    // The page reads the bytes before it hands the file over.
    let mut taken = Vec::new();
    for _ in 0..50 {
        assert!(
            frame.relay.take_files(Region::Channel).is_empty(),
            "the channel's region takes none"
        );
        taken = frame.relay.take_files(Region::Thread);
        if !taken.is_empty() {
            break;
        }
        two_frames().await;
    }
    let [(_, file)] = taken.as_slice() else {
        panic!("one file: {}", taken.len());
    };
    assert_eq!(file.name, "notes.txt");
    assert!(matches!(&file.data, Ok(data) if data.len().get() == 3));
    assert_eq!(field.value(), "", "the field forgets it");
}

/// `MURMURE-1000`, `MURMURE-1001`: a control past the count of `Unread` marks
/// everything read. It stands with no hover, on a phone too, and leaves with the
/// count. The page says it is done once the relay holds it, and not before.
#[wasm_bindgen_test]
async fn a_control_beside_the_unread_count_marks_everything_read() {
    let mark = ".murmure-unread-row .murmure-mark-all";
    let acme = Acme::new();
    for width in [1025, 390] {
        let frame = acme.frame_at(width).await;
        assert!(frame.query(mark).is_none(), "nothing unread, no control");
        let waiting = activity(acme.sales, ambre_bus::Activity::Active, Some((3, 1)));
        frame.absorb(waiting).await;
        let control = frame.query(mark).expect("the control stands by the count");
        let label = control.get_attribute("aria-label").unwrap_or_default();
        assert!(label.starts_with("Mark everything read"), "{label}");
        let (box_of, row) = (
            control.get_bounding_client_rect(),
            frame
                .query(".murmure-shortcut-unread .murmure-count")
                .unwrap()
                .get_bounding_client_rect(),
        );
        assert!(row.right() <= box_of.left(), "the count is not covered");
        let sent = frame.sent.get_untracked().len();
        frame.click(mark).await;
        assert!(matches!(
            frame.sent.get_untracked()[sent..],
            [LogicCommand::MarkAllRead]
        ));
        assert_eq!(
            frame
                .query(".murmure-shortcut-unread")
                .unwrap()
                .get_attribute("aria-pressed")
                .as_deref(),
            Some("false"),
            "the press narrows nothing"
        );

        let owner = Owner::new();
        owner.set();
        let toasts = ambre_chrome::Toasts::new();
        let host = document().create_element("div").unwrap();
        document().body().unwrap().append_child(&host).unwrap();
        let mount: web_sys::HtmlElement = host.clone().dyn_into().unwrap();
        let _shown = leptos::mount::mount_to(
            mount,
            move || view! { <ambre_chrome::ToastHost toasts=toasts /> },
        );
        let quiet = activity(acme.sales, ambre_bus::Activity::Quiet, Some((0, 0)));
        for (ev, said) in [(quiet, 0), (UiEvent::EverythingRead, 1)] {
            ambre_murmure::chrome::notify_read(toasts, &ev);
            frame.absorb(ev).await;
            leptos::task::tick().await;
            let shown = host.query_selector_all(".ambre-toast-spoken").unwrap();
            assert_eq!(shown.length(), said);
        }
        assert_eq!(
            host.query_selector(".ambre-toast-spoken")
                .unwrap()
                .and_then(|m| m.text_content())
                .as_deref(),
            Some("Everything is marked read.")
        );
        assert!(
            frame.query(mark).is_none(),
            "the control goes with the count"
        );
        host.remove();
    }
}

/// Three shortcuts head the channel list, above its groups (`MURMURE-818`). `Unread` counts
/// the channels with unread messages (`MURMURE-819`). A press narrows the list to them and the
/// channel shown, and a second press shows the whole list again (`MURMURE-820`). `Followed
/// threads` and `Bookmarks` open no view yet (`MURMURE-821`). No press sends anything
/// (`MURMURE-822`).
#[wasm_bindgen_test]
async fn the_shortcuts_head_the_list_and_unread_narrows_it() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    assert_eq!(
        frame.texts(".murmure-shortcut-name"),
        ["Followed threads", "Unread", "Bookmarks"]
    );
    let shortcuts = frame.query(".murmure-shortcuts").unwrap();
    let first_group = frame.query(".murmure-section").unwrap();
    assert_ne!(
        shortcuts.compare_document_position(&first_group)
            & web_sys::Node::DOCUMENT_POSITION_FOLLOWING,
        0,
        "the groups follow the shortcuts"
    );
    for waiting in [".murmure-shortcut-threads", ".murmure-shortcut-bookmarks"] {
        let el = frame.query(waiting).unwrap();
        assert_eq!(el.get_attribute("aria-disabled").as_deref(), Some("true"));
    }
    let count = ".murmure-shortcut-unread .murmure-count";
    assert!(frame.query(count).is_none(), "nothing unread, no count");

    frame
        .absorb(activity(
            acme.sales,
            ambre_bus::Activity::Active,
            Some((3, 1)),
        ))
        .await;
    frame
        .absorb(activity(acme.direct, ambre_bus::Activity::Active, None))
        .await;
    assert_eq!(frame.texts(count), ["2"]);

    frame.select("general").await;
    let sent = frame.sent.get_untracked().len();
    let unread = ".murmure-shortcut-unread";
    frame.click(unread).await;
    assert_eq!(
        frame
            .query(unread)
            .unwrap()
            .get_attribute("aria-pressed")
            .as_deref(),
        Some("true")
    );
    assert_eq!(
        frame.texts(".murmure-entry-name"),
        ["general", "sales", "Direct message"]
    );
    frame.click(".murmure-shortcut-threads").await;
    frame.click(".murmure-shortcut-bookmarks").await;
    frame.click(unread).await;
    assert_eq!(
        frame.texts(".murmure-entry-name"),
        [
            "general",
            "sales",
            "Private channel",
            "Direct message",
            "random"
        ]
    );
    assert_eq!(frame.sent.get_untracked().len(), sent, "no press sends");
}

/// A space with no channel yet shows its ready card to its owner, in place of the channel.
/// The card holds its mark, `<name> is ready` and the line that the user owns it alone
/// (`MURMURE-823`). It sends nothing before a form submits (`MURMURE-828`). The
/// command bar reads the name of the space and `Only you, for now`, and no control of a
/// channel (`MURMURE-824`). The card holds the controls of the space: a create sends the
/// channel (`MURMURE-825`). A viewer of an empty space, or a space with channels, shows no card.
#[wasm_bindgen_test]
async fn a_space_with_no_channel_shows_its_ready_card() {
    let space = Id::<Space>::mint();
    let shown = Id::<Channel>::mint();
    let frame = Frame::new(1025, MurmurePane::channel(shown)).await;
    let catalogue = |role| UiEvent::Space {
        space_id: space,
        event: SpaceEvent::Catalogue {
            name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Climbing Club").unwrap()),
            mark: Some(ambre_bus::SpaceMark {
                initials: ambre_core::Validated::<ambre_bus::SpaceInitials>::parse("CC").unwrap(),
                colour: ambre_bus::SpaceColour::Teal,
            }),
            role,
            categories: Vec::new(),
            channels: Vec::new(),
        },
    };
    frame
        .absorb(UiEvent::MemberChannels {
            channels: Vec::new(),
            spaces: vec![space],
            names: Vec::new(),
            peers: Vec::new(),
        })
        .await;
    frame.absorb(catalogue(ambre_bus::Role::Viewer)).await;
    assert!(frame.query(".murmure-ready").is_none(), "a viewer");
    assert_eq!(frame.texts(".murmure-channel-name"), ["general"]);

    assert!(
        frame
            .absorb(catalogue(ambre_bus::Role::Owner))
            .await
            .is_empty()
    );
    assert!(
        frame.sent.get_untracked().is_empty(),
        "the card sends nothing"
    );
    assert_eq!(frame.pane.get_untracked(), MurmurePane::channel(shown));
    assert_eq!(frame.texts(".murmure-ready .murmure-space-mark"), ["CC"]);
    assert_eq!(frame.texts(".murmure-ready h2"), ["Climbing Club is ready"]);
    assert_eq!(
        frame.style_of(".murmure-ready", "background-color"),
        resolved(&frame.inner, "var(--surface)"),
        "the card lies on the surface, as the mockup draws it"
    );
    assert!(
        frame
            .texts(".murmure-ready p")
            .concat()
            .starts_with("You are its owner, and its only member."),
        "{:?}",
        frame.texts(".murmure-ready p")
    );
    assert_eq!(frame.texts(".murmure-channel-name"), ["Climbing Club"]);
    assert_eq!(frame.texts(".murmure-channel-topic"), ["Only you, for now"]);
    assert!(
        frame
            .query(".murmure-channel-title > .murmure-entry-icon")
            .is_none()
    );
    assert_eq!(frame.style_of(".murmure-channel-tools", "display"), "none");
    let top = |selector: &str| {
        frame
            .query(selector)
            .unwrap()
            .get_bounding_client_rect()
            .top()
    };
    assert_eq!(
        top(".murmure-ready-acts .murmure-new-channel-toggle"),
        top(".murmure-ready-acts .murmure-space-invite-toggle"),
        "the two controls sit on one line"
    );
    assert!(frame.query(".murmure-composer-bar").is_none());

    assert!(
        frame
            .query(".murmure-ready-acts .murmure-space-invite-toggle")
            .is_some()
    );
    frame
        .click(".murmure-ready-acts .murmure-new-channel-toggle")
        .await;
    assert!(
        frame.sent.get_untracked().is_empty(),
        "a press opens the form"
    );
    frame
        .type_into(".murmure-new-channel-field", "boulder")
        .await;
    frame
        .click("form.murmure-new-channel button[type=\"submit\"]")
        .await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent.last(),
            Some(LogicCommand::Space {
                space_id,
                command: SpaceCommand::CreatePublicChannel { draft, .. },
            }) if *space_id == space && draft.name.as_str() == "boulder"
        ),
        "{sent:?}"
    );

    let acme = Acme::new();
    let frame = acme.frame().await;
    assert!(
        frame.query(".murmure-ready").is_none(),
        "a space with channels"
    );
}

/// Fills the field of the form of `class` with `text`, and submits it.
async fn submit_form(frame: &Frame, class: &str, text: &str) {
    let field: web_sys::HtmlInputElement = frame
        .query(&format!(".{class}-field"))
        .unwrap_or_else(|| panic!("the field of {class}"))
        .dyn_into()
        .unwrap();
    field.set_value(text);
    field
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    // A blank name holds the control back, so the page draws the name first.
    leptos::task::tick().await;
    frame.click(&format!(".{class} button[type=submit]")).await;
}

/// Presses Enter in the field `selector`, after it takes `text`, with no paint between the two.
fn type_then_enter(frame: &Frame, selector: &str, text: &str) {
    let field: web_sys::HtmlInputElement = frame
        .query(selector)
        .expect("the field")
        .dyn_into()
        .unwrap();
    field.set_value(text);
    field
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("Enter");
    init.set_bubbles(true);
    init.set_cancelable(true);
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init);
    field.dispatch_event(&ev.unwrap()).unwrap();
}

/// `MURMURE-987`: an Enter that follows the last letter at once sends the form.
/// The page has not drawn its button yet, and the browser sends no form whose
/// button is off. A blank name still creates nothing.
#[wasm_bindgen_test]
async fn an_enter_right_after_the_name_creates_the_channel() {
    let frame = empty_space(1025, ambre_bus::Role::Viewer).await;
    frame
        .click(".murmure-section[data-group=\"private\"] .murmure-section-add")
        .await;
    frame.sent.set(Vec::new());
    type_then_enter(&frame, ".murmure-new-channel-field", " ");
    assert!(frame.sent.get_untracked().is_empty(), "a blank name");
    type_then_enter(&frame, ".murmure-new-channel-field", "budget");
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent.as_slice(),
            [LogicCommand::Space {
                command: SpaceCommand::CreatePrivateChannel { draft, .. },
                ..
            }] if draft.name.as_str() == "budget"
        ),
        "{sent:?}"
    );
}

/// `MURMURE-987`: an Enter right after the name creates the space, and one
/// right after a link reads the link. A blank name creates nothing.
#[wasm_bindgen_test]
async fn an_enter_right_after_the_text_obeys_in_the_space_screen() {
    let frame = Acme::new().frame().await;
    frame.relay.open_space_screen();
    leptos::task::tick().await;
    frame.sent.set(Vec::new());
    type_then_enter(&frame, ".murmure-new-space-field", " ");
    assert!(frame.sent.get_untracked().is_empty(), "a blank name");
    type_then_enter(&frame, ".murmure-join-space-field", "a link cut short");
    leptos::task::tick().await;
    assert_eq!(
        attribute(&frame, ".murmure-sj-link", "data-refused").as_deref(),
        Some("true"),
        "the link was read"
    );
    type_then_enter(&frame, ".murmure-new-space-field", "Climbing Club");
    let sent = frame.sent.get_untracked();
    assert_eq!(sent.len(), 1, "{sent:?}");
}

/// `MURMURE-847`: the head of each public group offers its owner and its editors a `+` that shows
/// on hover. A press opens the form that creates a public channel in that space, and the foot of
/// the sidebar holds no control of the space. A viewer is offered no `+`, and no group but a
/// category offers one.
#[wasm_bindgen_test]
async fn a_category_head_offers_a_plus_that_creates_a_channel() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let category = ".murmure-section[data-group=\"category\"] .murmure-section-add";
    assert_eq!(frame.query_all_len(category), 0, "a viewer");
    frame
        .absorb(acme.catalogue_as(ambre_bus::Role::Editor))
        .await;
    assert!(frame.query_all_len(category) >= 1);
    assert!(
        frame
            .query(".murmure-section[data-group=\"direct\"] .murmure-section-add")
            .is_none()
    );
    assert!(frame.query(".murmure-space-actions").is_none());
    assert!(
        frame
            .query(".ambre-sidebar .murmure-new-channel-toggle")
            .is_none()
    );
    // The `+` is clear until the pointer rests on its head. A screen with no hover shows it
    // always, and a headless browser is one (the Murmure spaces spec, section 4).
    let no_hover = frame
        .frame
        .content_window()
        .and_then(|w| w.match_media("(hover: none)").ok().flatten())
        .is_some_and(|m| m.matches());
    let resting = if no_hover { "1" } else { "0" };
    assert_eq!(frame.style_of(category, "opacity"), resting);
    assert_eq!(frame.named_button(category), "Create a channel");
    frame.click(category).await;
    frame.sent.set(Vec::new());
    submit_form(&frame, "murmure-new-channel", "budget").await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent.as_slice(),
            [LogicCommand::Space {
                space_id,
                command: ambre_murmure::message::SpaceCommand::CreatePublicChannel { draft, .. },
            }] if *space_id == acme.space && draft.name.as_str() == "budget"
        ),
        "{sent:?}"
    );
    let created = frame.absorb(created(acme.space, sent_channel(&sent))).await;
    assert!(!created.is_empty(), "the channel shows");
    assert!(!dialog_open(&frame), "the dialog closes on the answer");
}

/// The channel the last creation of `sent` names.
fn sent_channel(sent: &[LogicCommand]) -> Id<Channel> {
    let Some(LogicCommand::Space { command, .. }) = sent.last() else {
        panic!("no creation left: {sent:?}");
    };
    match command {
        SpaceCommand::CreatePublicChannel { draft, .. } => draft.channel_id,
        SpaceCommand::CreatePrivateChannel { draft, .. } => draft.channel_id,
        _ => panic!("no creation left: {sent:?}"),
    }
}

/// The answer of the Logic thread: the relay holds `channel_id`.
fn created(space_id: Id<Space>, channel_id: Id<Channel>) -> UiEvent {
    UiEvent::Space {
        space_id,
        event: SpaceEvent::ChannelCreated { channel_id },
    }
}

/// Whether the dialog that creates a channel shows.
fn dialog_open(frame: &Frame) -> bool {
    let dialog: web_sys::HtmlDialogElement = frame
        .query(".murmure-create-channel")
        .expect("the dialog")
        .dyn_into()
        .expect("a dialog");
    dialog.open()
}

/// `MURMURE-970`, `MURMURE-972`, `MURMURE-973`: a viewer of a space presses the
/// `+` of its private channels. The dialog offers them no public channel. It
/// keeps the name on a refusal, and a second press creates the channel.
#[wasm_bindgen_test]
async fn a_viewer_creates_a_private_channel_and_a_refusal_keeps_its_name() {
    let frame = empty_space(1025, ambre_bus::Role::Viewer).await;
    let add = ".murmure-section[data-group=\"private\"] .murmure-section-add";
    assert_eq!(frame.named_button(add), "Create a private channel");
    frame.sent.set(Vec::new());
    frame.click(add).await;
    assert!(dialog_open(&frame));
    assert!(
        frame
            .query(".murmure-new-channel [role=\"radio\"]")
            .is_none(),
        "a viewer has no choice"
    );
    assert_eq!(
        frame.texts("dialog:not(.murmure-name-direct) .murmure-create-hint"),
        ["Only an owner or an editor of the space creates a public channel."]
    );
    let submit = "form.murmure-new-channel button[type=\"submit\"]";
    let off = |frame: &Frame| {
        frame
            .query(submit)
            .expect("the submit")
            .has_attribute("disabled")
    };
    assert!(off(&frame), "a blank name creates nothing");
    submit_form(&frame, "murmure-new-channel", "reading-club").await;
    let sent = frame.sent.get_untracked();
    let first = sent_channel(&sent);
    assert!(
        matches!(
            sent.as_slice(),
            [LogicCommand::Space {
                command: SpaceCommand::CreatePrivateChannel { draft, .. },
                ..
            }] if draft.name.as_str() == "reading-club"
        ),
        "{sent:?}"
    );
    assert!(off(&frame), "one creation at a time");
    let space = frame.relay.shown_space().get_untracked().expect("a space");
    frame
        .absorb(UiEvent::Space {
            space_id: space,
            event: SpaceEvent::ChannelFailed { channel_id: first },
        })
        .await;
    assert!(dialog_open(&frame));
    assert!(
        frame
            .texts(".murmure-new-channel [role=\"alert\"]")
            .concat()
            .contains("The channel was not created."),
    );
    let field: web_sys::HtmlInputElement = frame
        .query(".murmure-new-channel-field")
        .expect("the field")
        .dyn_into()
        .expect("a field");
    assert_eq!(field.value(), "reading-club");

    frame.click(submit).await;
    let second = sent_channel(&frame.sent.get_untracked());
    assert_ne!(first, second, "a new channel, never the refused one again");
    frame.absorb(created(space, second)).await;
    assert!(!dialog_open(&frame));
}

/// A message with no text, of a user nobody named.
fn plain_message() -> MessageView {
    MessageView {
        id: Id::<Message>::mint(),
        author: Id::<User>::mint(),
        ts: Instant::<Authored>::new(1_700_000_000_000),
        text: String::new(),
        mentions: Vec::new(),
        styles: Vec::new(),
        attachments: Vec::new(),
        reactions: Vec::new(),
        notice: None,
        edited: ambre_murmure::message::Revision::Original,
        deleted: ambre_murmure::message::Deletion::Live,
        thread: None,
        also_in_thread: None,
        call: None,
    }
}

/// `MURMURE-969`, `MURMURE-971`, `MURMURE-974`: an owner opens the dialog on a category, and
/// picks Private. The new channel shows a card that offers to invite, and the
/// first message takes the card away.
#[wasm_bindgen_test]
async fn a_new_private_channel_offers_to_invite_until_someone_writes() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame
        .absorb(acme.catalogue_as(ambre_bus::Role::Owner))
        .await;
    frame.sent.set(Vec::new());
    frame
        .click(".murmure-section[data-group=\"category\"] .murmure-section-add")
        .await;
    let who = |frame: &Frame| frame.texts(".murmure-create-who b").concat();
    assert!(who(&frame).contains("can find it, join it and read it"));
    // Neither choice is the button Enter presses: with a name typed, a press on
    // one creates nothing.
    frame
        .type_into(".murmure-new-channel-field", "budget")
        .await;
    frame
        .click(".murmure-new-channel [role=\"radio\"]:nth-of-type(2)")
        .await;
    assert!(
        frame.sent.get_untracked().is_empty(),
        "a choice submits nothing"
    );
    assert_eq!(who(&frame), "Only you hold its key at first.");
    submit_form(&frame, "murmure-new-channel", "budget-2027").await;
    let channel = sent_channel(&frame.sent.get_untracked());
    frame.absorb(created(acme.space, channel)).await;
    let mut members = acme.members(&[]);
    if let UiEvent::MemberChannels { channels, .. } = &mut members {
        channels.push(MemberChannel {
            channel_id: channel,
            place: ChannelPlace::Private(acme.space),
            members: None,
        });
    }
    frame.absorb(members).await;
    let invite = ".murmure-channel-ready .murmure-ready-invite";
    assert!(frame.query(invite).is_some());
    frame.click(invite).await;
    assert!(
        frame.query(".murmure-invite-picker").is_some(),
        "the list of the members to invite"
    );
    frame
        .absorb(UiEvent::Channel {
            channel_id: channel,
            event: ambre_murmure::message::MurmureEvent::Messages {
                segment: Id::<Segment>::mint(),
                messages: vec![plain_message()],
            },
        })
        .await;
    assert!(frame.query(".murmure-channel-ready").is_none());
}

/// `MURMURE-848`: the menu of the space switcher opens the people of the space shown, after the
/// spaces. Its words name the roles, and `Invite people` follows, for an owner alone.
#[wasm_bindgen_test]
async fn the_space_switcher_opens_the_people_of_the_space() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let words = |frame: &Frame, class: &str| frame.texts(class).concat().trim().to_owned();
    frame
        .absorb(acme.catalogue_as(ambre_bus::Role::Editor))
        .await;
    frame.click(".murmure-space-button").await;
    assert!(
        frame.query(".murmure-space-invite-item").is_none(),
        "an editor"
    );
    assert_eq!(words(&frame, ".murmure-space-people-item"), "People...");
    frame.click(".murmure-space-button").await;
    frame
        .absorb(acme.catalogue_as(ambre_bus::Role::Owner))
        .await;
    for item in [".murmure-space-people-item", ".murmure-space-invite-item"] {
        frame.click(".murmure-space-button").await;
        assert_eq!(
            words(&frame, ".murmure-space-people-item"),
            "People and roles..."
        );
        let items: Vec<String> = frame
            .inner
            .query_selector_all(".murmure-space-menu button")
            .unwrap()
            .values()
            .into_iter()
            .filter_map(|n| n.ok()?.dyn_into::<web_sys::Element>().ok())
            .map(|el| el.class_name())
            .collect();
        let at = |class: &str| items.iter().position(|c| c.contains(class));
        assert!(
            at("murmure-space-row") < at("murmure-space-people-item")
                && at("murmure-space-people-item") < at("murmure-space-invite-item")
                && at("murmure-space-invite-item") < at("murmure-new-space-toggle"),
            "{items:?}"
        );
        assert_eq!(
            frame
                .query(item)
                .and_then(|b| b.get_attribute("role"))
                .as_deref(),
            Some("menuitem")
        );
        frame.click(item).await;
        assert!(
            frame.query(".murmure-space-menu").is_none(),
            "the menu closes"
        );
        assert_eq!(frame.relay.people.get_untracked(), Some(acme.space));
        frame.relay.people.set(None);
    }
}

/// A shell in a frame of `width` by 800 pixels, on the one space `Climbing Club`, which holds no
/// channel and where the user plays `role`.
async fn empty_space(width: u32, role: ambre_bus::Role) -> Frame {
    let space = Id::<Space>::mint();
    let frame = Frame::sized(width, 800, MurmureRelay::new()).await;
    frame
        .absorb(UiEvent::MemberChannels {
            channels: Vec::new(),
            spaces: vec![space],
            names: Vec::new(),
            peers: Vec::new(),
        })
        .await;
    frame
        .absorb(UiEvent::Space {
            space_id: space,
            event: SpaceEvent::Catalogue {
                name: Some(
                    ambre_core::Validated::<ambre_core::Name>::parse("Climbing Club").unwrap(),
                ),
                mark: None,
                role,
                categories: Vec::new(),
                channels: Vec::new(),
            },
        })
        .await;
    frame
}

/// Whether the element `selector` names draws a box on screen.
fn on_screen(frame: &Frame, selector: &str) -> bool {
    frame.query(selector).is_some_and(|el| {
        let rect = el.get_bounding_client_rect();
        rect.width() > 0.0 && rect.height() > 0.0
    })
}

/// Under the phone width, the channel list names its space in the switcher alone
/// (`MURMURE-869`). A space with no channel names itself in the channel header beside the
/// sidebar, so a phone list shows that header with no name.
#[wasm_bindgen_test]
async fn a_phone_list_names_its_space_once() {
    let frame = empty_space(390, ambre_bus::Role::Owner).await;
    assert_eq!(frame.texts(".murmure-space-button-name"), ["Climbing Club"]);
    assert!(
        !on_screen(&frame, ".murmure-channel-title"),
        "the header of the list names nothing"
    );
    assert!(!on_screen(&frame, ".murmure-channel-topic"));
    let tablet = empty_space(600, ambre_bus::Role::Owner).await;
    assert!(
        on_screen(&tablet, ".murmure-channel-title"),
        "beside the sidebar, the header names the space"
    );
}

/// In a space with no channel, the head `Channels` holds the `+` of a category head for its
/// owner, whose form sends the creation (`MURMURE-870`). A viewer reads no `+`.
#[wasm_bindgen_test]
async fn an_empty_space_offers_the_plus_on_its_head() {
    let frame = empty_space(390, ambre_bus::Role::Owner).await;
    let add = ".murmure-empty-space-head .murmure-section-add";
    assert!(on_screen(&frame, add), "the owner reads the +");
    assert_eq!(
        frame.style_of(add, "opacity"),
        "1",
        "a phone shows it at rest"
    );
    assert_eq!(
        attribute(&frame, add, "aria-label").as_deref(),
        Some("Create a channel")
    );
    frame.click(add).await;
    frame.sent.set(Vec::new());
    submit_form(&frame, "murmure-new-channel", "crags").await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent.as_slice(),
            [LogicCommand::Space {
                command: ambre_murmure::message::SpaceCommand::CreatePublicChannel { draft, .. },
                ..
            }] if draft.name.as_str() == "crags"
        ),
        "{sent:?}"
    );
    let viewer = empty_space(390, ambre_bus::Role::Viewer).await;
    assert!(viewer.query(add).is_none(), "a viewer reads no +");
}

/// The account takes each change the page asked for, as the Logic thread
/// answers it, and the page redraws.
async fn answer_settings(frame: &Frame) {
    let changes = frame.settings.get_untracked();
    frame.prefs.update(|prefs| {
        for change in changes {
            match change {
                ambre_client_core::SettingChange::ChannelLevel(channel, level) => {
                    prefs.set_level(channel, level);
                }
                ambre_client_core::SettingChange::ChannelVisibility(channel, visibility) => {
                    prefs.set_visibility(channel, visibility);
                }
                _ => {}
            }
        }
    });
    leptos::task::tick().await;
}

/// The bell names the level in force, and opens the three levels (`MURMURE-1015`). Mentions sends
/// that level at once, and the dialog stays (`MURMURE-278`). The answer of the account dims the
/// entry and drops its count (`MURMURE-917`). Every message sends the level all (`MURMURE-918`).
/// None sends a command to the channel or the space (`MURMURE-279`).
#[wasm_bindgen_test]
async fn the_bell_opens_the_levels_and_a_choice_applies_at_once() {
    use ambre_client_core::{NotifyLevel, SettingChange};
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.relay.pane.set(MurmurePane::channel(acme.sales));
    frame
        .absorb(activity(
            acme.sales,
            ambre_bus::Activity::Active,
            Some((4, 0)),
        ))
        .await;
    let bell = || attribute(&frame, ".murmure-notify-toggle", "aria-label");
    let checked = || -> Vec<bool> {
        let rows = frame
            .inner
            .query_selector_all(".murmure-level input")
            .unwrap();
        (0..rows.length())
            .filter_map(|at| rows.item(at)?.dyn_into::<web_sys::HtmlInputElement>().ok())
            .map(|input| input.checked())
            .collect()
    };
    let before = frame.sent.get_untracked().len();
    for (word, level, picked, muted, words) in [
        (
            "mentions",
            NotifyLevel::Mentions,
            [false, true, false],
            "true",
            "Notifications: Mentions",
        ),
        (
            "none",
            NotifyLevel::Nothing,
            [false, false, true],
            "true",
            "Notifications: Nothing",
        ),
        (
            "all",
            NotifyLevel::All,
            [true, false, false],
            "false",
            "Notifications: Every message",
        ),
    ] {
        frame.settings.set(Vec::new());
        if frame.query("dialog.murmure-levels[open]").is_none() {
            frame.click(".murmure-notify-toggle").await;
        }
        let title = frame.query("dialog.murmure-levels h2").unwrap();
        assert_eq!(
            title.text_content().as_deref(),
            Some("Notifications of #sales")
        );
        frame
            .click(&format!(".murmure-level[data-level={word}] input"))
            .await;
        assert_eq!(
            frame.settings.get_untracked(),
            [SettingChange::ChannelLevel(acme.sales, level)]
        );
        answer_settings(&frame).await;
        assert_eq!(checked(), picked, "{word}: the dialog stays and reads it");
        assert_eq!(bell().as_deref(), Some(words));
        frame.relay.pane.set(MurmurePane::channel(acme.general));
        leptos::task::tick().await;
        let sales = frame.entry("sales");
        assert_eq!(sales.get_attribute("data-muted").as_deref(), Some(muted));
        assert_eq!(
            sales.query_selector(".murmure-count").unwrap().is_none(),
            muted == "true",
            "a muted channel counts nothing"
        );
        frame.relay.pane.set(MurmurePane::channel(acme.sales));
        leptos::task::tick().await;
    }
    frame.click(".murmure-levels-close").await;
    assert!(frame.query("dialog.murmure-levels[open]").is_none());
    assert_eq!(
        frame.sent.get_untracked().len(),
        before,
        "a level sends nothing to the channel or the space"
    );
}

/// `MURMURE-1021`: a channel at Nothing counts a mention on a faint badge, and its name is not
/// bold. At Mentions the badge keeps the colour of a mention.
#[wasm_bindgen_test]
async fn a_channel_at_nothing_counts_a_mention_on_a_faint_badge() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let counted = activity(acme.sales, ambre_bus::Activity::Active, Some((4, 1)));
    frame.absorb(counted).await;
    let rgb = |c: ambre_draw::Color| {
        let [r, g, b, _] = c.to_rgba8().to_u8_array();
        format!("rgb({r}, {g}, {b})")
    };
    let theme = &ambre_canvas::theme::CHROME_LIGHT;
    for (word, ink, weight) in [
        ("mentions", rgb(theme.mention), "650"),
        ("none", rgb(theme.text_faint), "400"),
    ] {
        frame.relay.pane.set(MurmurePane::channel(acme.sales));
        leptos::task::tick().await;
        frame.click(".murmure-notify-toggle").await;
        frame.settings.set(Vec::new());
        frame
            .click(&format!(".murmure-level[data-level={word}] input"))
            .await;
        answer_settings(&frame).await;
        frame.click(".murmure-levels-close").await;
        frame.relay.pane.set(MurmurePane::channel(acme.general));
        leptos::task::tick().await;
        let badge = ".murmure-mention-badge";
        let shown = frame.query(badge).and_then(|el| el.text_content());
        assert_eq!(shown.as_deref(), Some("1"), "{word}");
        assert_eq!(frame.style_of(badge, "background-color"), ink, "{word}");
        let entry = format!(".murmure-entry[data-level={word}]");
        assert_eq!(frame.style_of(&entry, "font-weight"), weight, "{word}");
    }
}

/// The menu of a direct message names the level in force, and its dialog offers two
/// (`MURMURE-1016`). A direct message at Nothing rings nothing (`MURMURE-1017`).
#[wasm_bindgen_test]
async fn a_direct_message_offers_two_levels_and_rings_nothing_at_nothing() {
    use ambre_murmure::ui::call_ring::Ring;
    let acme = Acme::new();
    let frame = acme.frame().await;
    let _page = Rung::mount(&frame, crate::call_ring::Answers::Here);
    frame.relay.pane.set(MurmurePane::channel(acme.direct));
    leptos::task::tick().await;
    frame.click(".murmure-channel-menu-toggle").await;
    let row = ".murmure-channel-act[data-act=notify]";
    assert_eq!(frame.texts(&format!("{row} small")), ["Every message"]);
    frame.click(row).await;
    assert_eq!(
        frame.texts(".murmure-level b"),
        ["Every message", "Nothing"]
    );
    frame.click(".murmure-level[data-level=none] input").await;
    answer_settings(&frame).await;
    crate::call_ring::heard(
        &frame.relay,
        acme.direct,
        Rung::cue(ambre_bus::CueKind::Ring),
    );
    assert_eq!(crate::call_ring::ring().get_untracked(), Ring::Quiet);
}

/// A press of the hide opens a dialog that says the user stays a member,
/// and sends nothing yet (`MURMURE-282`). Hide sends the visibility alone,
/// and the entry leaves the sidebar (`MURMURE-280`, `MURMURE-283`). The
/// header of the hidden channel then offers the show, which sends at once
/// (`MURMURE-919`). Leave instead sends the leave of the channel.
#[wasm_bindgen_test]
async fn the_hide_control_asks_first_and_offers_to_leave() {
    use ambre_client_core::{ChannelVisibility, SettingChange};
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.relay.pane.set(MurmurePane::channel(acme.sales));
    leptos::task::tick().await;
    let before = frame.sent.get_untracked().len();
    frame.click(".murmure-hide-toggle").await;
    assert!(
        frame.settings.get_untracked().is_empty(),
        "nothing before Hide"
    );
    let words = frame.texts(".murmure-hide p").concat();
    assert!(words.contains("You stay a member"), "{words}");
    assert!(frame.query(".murmure-hide-leave").is_some());
    frame.click(".murmure-hide-confirm").await;
    assert_eq!(
        frame.settings.get_untracked(),
        [SettingChange::ChannelVisibility(
            acme.sales,
            ChannelVisibility::Hidden
        )]
    );
    assert_eq!(
        frame.sent.get_untracked().len(),
        before,
        "a hide leaves no channel"
    );
    answer_settings(&frame).await;
    let grouped = ".murmure-section:not([data-group=\"hidden\"]) .murmure-entry-name";
    assert!(
        !frame.texts(grouped).iter().any(|n| n == "sales"),
        "the hidden channel leaves its group"
    );
    frame.settings.set(Vec::new());
    frame.click(".murmure-hide-toggle").await;
    assert_eq!(
        frame.settings.get_untracked(),
        [SettingChange::ChannelVisibility(
            acme.sales,
            ChannelVisibility::Shown
        )],
        "the show sends at once"
    );
    answer_settings(&frame).await;
    assert!(frame.texts(grouped).iter().any(|n| n == "sales"));

    frame.click(".murmure-hide-toggle").await;
    frame.click(".murmure-hide-leave").await;
    assert_eq!(
        frame.relay.parting.get_untracked(),
        Some(acme.leaves_sales()),
        "the shell leaves it"
    );
}

/// `MURMURE-982`, `MURMURE-983`: a press on the head of the hidden group lists
/// the channels the user hid. A press on one opens it, and it stays hidden. Its
/// button shows it again, while another channel is on screen.
#[wasm_bindgen_test]
async fn the_hidden_group_opens_a_channel_and_shows_it_again() {
    use ambre_client_core::{ChannelVisibility, SettingChange};
    let group = ".murmure-section[data-group=\"hidden\"]";
    let acme = Acme::new();
    let frame = acme.frame().await;
    assert!(frame.query(group).is_none(), "nothing is hidden");
    frame
        .prefs
        .update(|p| p.set_visibility(acme.sales, ChannelVisibility::Hidden));
    leptos::task::tick().await;
    leptos::task::tick().await;
    let names = format!("{group} .murmure-entry-name");
    assert_eq!(
        frame.texts(&format!("{group} .murmure-section-hidden")),
        ["1"]
    );
    assert!(frame.texts(&names).is_empty(), "folded at first");
    frame
        .click(&format!("{group} .murmure-section-title"))
        .await;
    assert_eq!(frame.texts(&names), ["sales"]);

    frame.select("sales").await;
    assert_eq!(frame.pane.get_untracked().shown_channel(), Some(acme.sales));
    assert!(frame.settings.get_untracked().is_empty(), "it stays hidden");

    frame.select("general").await;
    let eye = format!("{group} .murmure-entry-show");
    assert!(frame.width_of(&eye) > 0.0, "drawn with no hover");
    let middle = |selector: &str| {
        let at = frame.query(selector).unwrap().get_bounding_client_rect();
        at.top() + at.height() / 2.0
    };
    let off = middle(&eye) - middle(&format!("{group} .murmure-entry"));
    assert!(off.abs() < 1.0, "on the line of its channel: {off} px off");
    frame.click(&eye).await;
    assert_eq!(
        frame.settings.get_untracked(),
        [SettingChange::ChannelVisibility(
            acme.sales,
            ChannelVisibility::Shown
        )]
    );
    answer_settings(&frame).await;
    assert!(
        frame.query(group).is_none(),
        "the group leaves with the last"
    );
}

fn name(text: &str) -> ambre_core::Validated<ambre_core::Name> {
    ambre_core::Validated::<ambre_core::Name>::parse(text).unwrap()
}

impl Acme {
    fn leaves_sales(&self) -> Parting {
        Parting::LeaveChannel {
            channel: self.sales,
            space: self.space,
            visibility: Visibility::Public,
            name: "#sales".to_owned(),
        }
    }
}

impl Frame {
    /// Opens the menu of `name` with a right click on its row.
    async fn right_click(&self, name: &str) {
        let init = web_sys::MouseEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        init.set_client_x(40);
        init.set_client_y(HEIGHT as i32 - 10);
        let event =
            web_sys::MouseEvent::new_with_mouse_event_init_dict("contextmenu", &init).unwrap();
        let shown = self.entry(name).dispatch_event(&event).unwrap();
        assert!(!shown, "the menu of the browser stays away");
        leptos::task::tick().await;
        leptos::task::tick().await;
    }

    fn acts(&self) -> Vec<String> {
        self.texts(".murmure-channel-act")
    }
}

/// `MURMURE-979`: the name in the header opens the menu of a channel, and so
/// does a right click on a row. Each offers what the user may do there: an
/// owner of the space deletes a public channel, and nobody leaves a direct
/// message from it.
#[wasm_bindgen_test]
async fn the_menu_of_a_channel_opens_from_its_name_and_its_row() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.relay.pane.set(MurmurePane::channel(acme.sales));
    leptos::task::tick().await;
    frame.click(".murmure-channel-menu-toggle").await;
    leptos::task::tick().await;
    assert_eq!(
        frame.acts(),
        [
            "Members",
            "Pinned messages",
            "Notifications...",
            "Hide",
            "Leave channel"
        ],
        "a viewer deletes nothing"
    );
    leptos::task::tick().await;
    assert_eq!(
        frame
            .inner
            .active_element()
            .unwrap()
            .get_attribute("data-act"),
        Some("members".to_owned()),
        "the keys reach the menu"
    );
    frame.click("[data-act=\"leave\"]").await;
    assert_eq!(
        frame.relay.parting.get_untracked(),
        Some(acme.leaves_sales())
    );
    assert!(frame.query(".murmure-channel-menu").is_none());
    assert_eq!(
        frame.relay.pane.get_untracked().shown_channel(),
        Some(acme.sales)
    );

    frame
        .absorb(acme.catalogue_as(ambre_bus::Role::Owner))
        .await;
    frame.right_click("general").await;
    assert_eq!(
        frame.acts(),
        [
            "Members",
            "Pinned messages",
            "Topic and category...",
            "Notifications...",
            "Hide",
            "Leave channel",
            "Delete channel"
        ]
    );
    let menu = frame.query(".murmure-channel-menu").unwrap();
    assert!(
        menu.get_bounding_client_rect().bottom() <= f64::from(HEIGHT),
        "the menu of the last row stays in the window"
    );
    frame.click("[data-act=\"delete\"]").await;
    assert_eq!(
        frame.relay.parting.get_untracked(),
        Some(Parting::DeleteChannel {
            channel: acme.general,
            space: acme.space,
            name: "#general".to_owned(),
        })
    );
}

/// `MURMURE-979`: a private channel opens before the question of its
/// departure, since only an open channel lists its members.
#[wasm_bindgen_test]
async fn a_private_channel_opens_before_the_user_leaves_it() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame
        .relay
        .sidebar
        .update(|s| s.set_name(acme.board, Some(name("board"))));
    leptos::task::tick().await;
    frame.right_click("board").await;
    assert_eq!(
        frame.acts(),
        [
            "Members",
            "Pinned messages",
            "Notifications...",
            "Hide",
            "Leave channel..."
        ],
        "the owner of the space owns no private channel"
    );
    frame.click("[data-act=\"leave\"]").await;
    assert!(
        matches!(
            frame.relay.parting.get_untracked(),
            Some(Parting::LeaveChannel { channel, visibility: Visibility::Private, .. })
                if channel == acme.board
        ),
        "{:?}",
        frame.relay.parting.get_untracked()
    );
    assert_eq!(
        frame.relay.pane.get_untracked().shown_channel(),
        Some(acme.board)
    );
}

/// `MURMURE-980`: the menu of the switcher leaves the space, and an owner
/// deletes it there.
#[wasm_bindgen_test]
async fn the_switcher_leaves_the_space_and_an_owner_deletes_it() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.relay.pane.set(MurmurePane::channel(acme.sales));
    leptos::task::tick().await;
    frame.click(".murmure-space-button").await;
    assert!(frame.query(".murmure-space-delete-item").is_none());
    frame.click(".murmure-space-leave-item").await;
    let (space, name) = (acme.space, "Acme".to_owned());
    assert_eq!(
        frame.relay.parting.get_untracked(),
        Some(Parting::LeaveSpace {
            space,
            name: name.clone()
        })
    );
    frame
        .absorb(acme.catalogue_as(ambre_bus::Role::Owner))
        .await;
    frame.click(".murmure-space-button").await;
    frame.click(".murmure-space-delete-item").await;
    assert_eq!(
        frame.relay.parting.get_untracked(),
        Some(Parting::DeleteSpace { space, name })
    );
}

/// `MURMURE-981`: a member who had a channel open reads that an owner deleted
/// it, until they open another one. A member who left it reads nothing.
#[wasm_bindgen_test]
async fn the_page_of_a_deleted_channel_says_who_brings_it_back() {
    let acme = Acme::new();
    let trash_sales = async |frame: &Frame| {
        frame.relay.pane.set(MurmurePane::channel(acme.sales));
        leptos::task::tick().await;
        frame
            .absorb(UiEvent::Channel {
                channel_id: acme.sales,
                event: MurmureEvent::Trashed,
            })
            .await;
        assert_eq!(
            frame.texts(".murmure-gone :is(h2, p)"),
            [
                "The owner deleted #sales",
                "It can come back for 30 days. Ask an owner of Acme."
            ]
        );
    };
    let frame = acme.frame().await;
    trash_sales(&frame).await;
    assert!(frame.width_of(".murmure-gone") > 0.0);
    assert_eq!(frame.width_of(".murmure-gone-back"), 0.0, "the list shows");
    frame.select("general").await;
    leptos::task::tick().await;
    assert!(frame.query(".murmure-gone").is_none());
    frame
        .absorb(UiEvent::Channel {
            channel_id: acme.general,
            event: MurmureEvent::Left,
        })
        .await;
    assert!(frame.query(".murmure-gone").is_none(), "a departure");

    // A phone shows the page before the list it falls back to.
    let phone = acme.frame_at(390).await;
    trash_sales(&phone).await;
    assert_eq!(phone.regions().await.shown(), (false, true, false));
    phone.click(".murmure-gone-back").await;
    leptos::task::tick().await;
    assert!(phone.query(".murmure-gone").is_none());
    assert_eq!(phone.regions().await.shown(), (true, false, false));
}

fn link_to(channel: Id<Channel>) -> ambre_murmure::ui::message_link::MessageLink {
    ambre_murmure::ui::message_link::MessageLink {
        channel,
        at: ambre_murmure::MessageRef {
            segment: Id::<ambre_core::id::Segment>::mint(),
            message: Id::<Message>::mint(),
        },
        reply: None,
    }
}

/// `MURMURE-352`: a link to a channel the user does not see opens one page,
/// which names nothing. It goes once the user opens another channel, and a
/// phone shows it before its list.
#[wasm_bindgen_test]
async fn a_link_the_user_cannot_follow_says_so_and_names_nothing() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let words = [
        "You cannot open this message",
        "Its channel does not exist, or you are not a member of it. Ask the person who sent you the link.",
    ];
    frame
        .relay
        .arriving
        .set(Some(link_to(Id::<Channel>::mint())));
    leptos::task::tick().await;
    assert_eq!(frame.texts(".murmure-link-page :is(h2, p)"), words);
    assert!(frame.query(".murmure-link-join").is_none());
    assert!(
        frame.sent.get_untracked().is_empty(),
        "the relay hears nothing"
    );
    frame.select("general").await;
    leptos::task::tick().await;
    assert!(frame.query(".murmure-link-page").is_none());

    let phone = acme.frame_at(390).await;
    phone
        .relay
        .arriving
        .set(Some(link_to(Id::<Channel>::mint())));
    leptos::task::tick().await;
    assert_eq!(phone.regions().await.shown(), (false, true, false));
    phone.click(".murmure-gone-back").await;
    leptos::task::tick().await;
    assert_eq!(phone.regions().await.shown(), (true, false, false));
}

/// `MURMURE-942`: a link to a public channel the user has not
/// joined names it. The press on its button joins, and the message is then
/// looked for with no other press.
#[wasm_bindgen_test]
async fn a_link_to_a_channel_to_join_joins_it_and_follows() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let link = link_to(acme.random);
    frame.relay.arriving.set(Some(link));
    leptos::task::tick().await;
    assert_eq!(
        frame.texts(".murmure-link-page h2"),
        ["You have not joined #random"]
    );
    frame.click(".murmure-link-join").await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(sent[..], [LogicCommand::Space {
            space_id,
            command: SpaceCommand::JoinChannel { channel_id },
        }] if space_id == acme.space && channel_id == acme.random),
        "{sent:?}"
    );
    let joined = SpaceEvent::Joined {
        channel_id: acme.random,
    };
    frame
        .absorb(UiEvent::Space {
            space_id: acme.space,
            event: joined,
        })
        .await;
    frame.absorb(acme.members(&[acme.random])).await;
    leptos::task::tick().await;
    assert!(frame.query(".murmure-link-page").is_none());
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(sent[1..], [LogicCommand::Channel {
            channel_id,
            command: ambre_murmure::message::MurmureCommand::SeekMessage { segment, message },
        }] if channel_id == acme.random
            && segment == link.at.segment
            && message == link.at.message),
        "{sent:?}"
    );
}

/// `MURMURE-986`: a message in another channel changes the sidebar, and leaves
/// the invite list open under the hand of the user. Another channel shown
/// closes it.
#[wasm_bindgen_test]
async fn the_invite_list_stays_open_while_the_sidebar_changes() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.relay.pane.set(MurmurePane::channel(acme.board));
    leptos::task::tick().await;
    frame.click(".murmure-invite-toggle").await;
    leptos::task::tick().await;
    frame
        .absorb(activity(
            acme.sales,
            ambre_bus::Activity::Active,
            Some((1, 0)),
        ))
        .await;
    leptos::task::tick().await;
    assert!(frame.query(".murmure-invite-picker").is_some());
    frame.relay.pane.set(MurmurePane::channel(acme.direct));
    leptos::task::tick().await;
    leptos::task::tick().await;
    assert!(frame.query(".murmure-invite-picker").is_none());
}

/// The pins event of `channel`: each pin on its message, as the engine sends
/// it. A pin with no message is still loading.
fn pins(channel_id: Id<Channel>, pinned: &[Option<MessageView>]) -> UiEvent {
    use ambre_murmure::message::{MurmureEvent, Pin, PinShown, PinView};
    let pins = pinned
        .iter()
        .map(|message| PinView {
            pin: Pin {
                segment: Id::<Segment>::mint(),
                message: message
                    .as_ref()
                    .map_or_else(Id::<ambre_core::id::Message>::mint, |m| m.id),
                pinned_at: Instant::<Authored>::new(5),
            },
            shown: message.clone().map_or(PinShown::Loading, |message| {
                PinShown::Message(Box::new(message))
            }),
        })
        .collect();
    UiEvent::Channel {
        channel_id,
        event: MurmureEvent::Pins { pins },
    }
}

/// `MURMURE-781`, `MURMURE-339`, `MURMURE-347`: the header
/// counts the pins, and its press opens the list, in the order the engine
/// gives. It asks for the pins, and moves no read cursor. A press brings the
/// channel to the message, and the list stays open beside it.
#[wasm_bindgen_test]
async fn the_header_counts_the_pins_and_opens_their_list() {
    use ambre_murmure::message::MurmureCommand;
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.select("general").await;
    assert_eq!(
        frame.named_button(".murmure-pins-toggle"),
        "Pinned messages"
    );
    let words = |text: &str| MessageView {
        id: Id::<ambre_core::id::Message>::mint(),
        text: text.to_owned(),
        ..plain_message()
    };
    let newest = words("Room 4, at nine");
    frame
        .absorb(pins(
            acme.general,
            &[Some(newest.clone()), None, Some(words("The plan"))],
        ))
        .await;
    leptos::task::tick().await;
    assert_eq!(
        frame.named_button(".murmure-pins-toggle"),
        "Pinned messages, 3"
    );
    frame.sent.set(Vec::new());
    frame.click(".murmure-pins-toggle").await;
    leptos::task::tick().await;
    assert_eq!(
        frame.texts(".murmure-pin-text"),
        ["Room 4, at nine", "Loading...", "The plan"]
    );
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent[..],
            [LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::ListPins,
            }] if channel_id == acme.general
        ),
        "the list alone, and no cursor: {sent:?}"
    );
    frame.click(".murmure-pin-show").await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent[1..],
            [LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::SeekMessage { message, .. },
            }] if channel_id == acme.general && message == newest.id
        ),
        "{sent:?}"
    );
    assert!(frame.query(".murmure-pins").is_some(), "the list stays");
    frame.click(".murmure-pins .murmure-thread-close").await;
    assert!(frame.query(".murmure-pins").is_none());
}

/// The menu of the channel opens the same list of pins as the header.
/// With no pin, the list says what a pin is for.
#[wasm_bindgen_test]
async fn the_menu_of_the_channel_opens_an_empty_list_of_pins() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.select("general").await;
    frame.click(".murmure-channel-menu-toggle").await;
    leptos::task::tick().await;
    frame.click(".murmure-channel-act[data-act=\"pins\"]").await;
    leptos::task::tick().await;
    assert_eq!(frame.texts(".murmure-pins-empty b"), ["Nothing is pinned"]);
    assert!(frame.query(".murmure-pinned").is_none());
}

/// `MURMURE-343`: an editor unpins one message from the list,
/// and the press names it alone. A viewer reads the list, with no way to
/// unpin. A phone gives the whole width to the list, and a press on a message
/// goes back to the channel.
#[wasm_bindgen_test]
async fn an_editor_unpins_from_the_list_and_a_viewer_cannot() {
    use ambre_murmure::message::MurmureCommand;
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.select("general").await;
    let message = plain_message();
    let listed = pins(acme.general, &[Some(message.clone())]);
    frame.absorb(listed).await;
    frame.click(".murmure-pins-toggle").await;
    leptos::task::tick().await;
    assert!(frame.query(".murmure-pin-show").is_some());
    assert!(frame.query(".murmure-pin-unpin").is_none(), "a viewer");
    frame
        .absorb(acme.catalogue_as(ambre_bus::Role::Editor))
        .await;
    leptos::task::tick().await;
    frame.sent.set(Vec::new());
    frame.click(".murmure-pin-unpin").await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent[..],
            [LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::Unpin { message: unpinned },
            }] if channel_id == acme.general && unpinned == message.id
        ),
        "{sent:?}"
    );

    let phone = acme.frame_at(390).await;
    phone.select("general").await;
    phone.absorb(pins(acme.general, &[Some(message)])).await;
    phone.relay.pane.set(MurmurePane::Pins {
        channel: acme.general,
    });
    leptos::task::tick().await;
    leptos::task::tick().await;
    assert_eq!(phone.regions().await.shown(), (false, false, true));
    phone.click(".murmure-pin-show").await;
    leptos::task::tick().await;
    assert_eq!(phone.regions().await.shown(), (false, true, false));
}

/// `MURMURE-341`: a channel at its cap refuses the pin and says so, with the
/// way to its list. A message pinned says for whom, and offers its undo.
#[wasm_bindgen_test]
async fn a_refused_pin_says_why() {
    use ambre_murmure::message::{MurmureCommand, MurmureEvent, PinAnswer};
    let acme = Acme::new();
    let frame = acme.frame().await;
    frame.select("general").await;
    let toasts = ambre_chrome::Toasts::new();
    let send = {
        let sent = frame.sent;
        Callback::new(move |command| sent.update(|s| s.push(command)))
    };
    let message = Id::<Message>::mint();
    let tell = |answer| {
        let ev = UiEvent::Channel {
            channel_id: acme.general,
            event: MurmureEvent::PinAnswered { message, answer },
        };
        ambre_murmure::chrome::notify_pin(toasts, frame.relay, send, &ev);
    };
    let host = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&host).unwrap();
    let mount: web_sys::HtmlElement = host.clone().dyn_into().unwrap();
    let _notices = mount_to(
        mount,
        move || view! { <ambre_chrome::ToastHost toasts=toasts /> },
    );
    // The newest notice comes last.
    let last = |part: &str| {
        let shown = host
            .query_selector_all(&format!(".ambre-toast-{part}"))
            .unwrap();
        shown
            .item(shown.length().checked_sub(1).expect("a notice"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
            .expect("an element")
    };
    let said = || last("message").text_content().unwrap_or_default();
    frame.absorb(pins(acme.general, &[None, None])).await;
    frame.sent.set(Vec::new());
    tell(PinAnswer::Full);
    leptos::task::tick().await;
    assert_eq!(
        said(),
        "2 messages are pinned in #general. Unpin one first."
    );
    assert_eq!(last("action").text_content().unwrap(), "Show pins");
    last("action").click();
    assert!(matches!(
        frame.relay.pane.get_untracked(),
        MurmurePane::Pins { channel } if channel == acme.general
    ));
    // The list then asks for its pins.
    leptos::task::tick().await;
    frame.sent.set(Vec::new());

    tell(PinAnswer::Pinned);
    leptos::task::tick().await;
    assert_eq!(said(), "Pinned for everyone in #general.");
    assert_eq!(last("action").text_content().unwrap(), "Undo");
    last("action").click();
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent[..],
            [LogicCommand::Channel {
                command: MurmureCommand::Unpin { message: undone },
                ..
            }] if undone == message
        ),
        "{sent:?}"
    );
    tell(PinAnswer::Refused);
    leptos::task::tick().await;
    assert_eq!(said(), "This message could not be pinned.");
    host.remove();
}

/// The link of the last invite takes a line under the controls of the channel, on
/// a desktop and on a phone. It pushes the list down, so it covers no message,
/// and it lets the list of the members to invite show whole. Another channel puts
/// it away (`SYNC-435`).
#[wasm_bindgen_test]
async fn the_invite_link_takes_a_line_under_the_controls() {
    let acme = Acme::new();
    for width in [1280, 390] {
        let frame = acme.frame_at(width).await;
        frame.select("general").await;
        let header = ".murmure-channel-header";
        let before = frame.width_of(header);
        let link = Some(super::InviteLink {
            document_id: Id::<ambre_core::id::Document>::mint(),
            inviter: ambre_core::FixedBytes::<ambre_core::InviterPin>::from_array([7; 32]),
        });
        frame.invite_link.set(link);
        leptos::task::tick().await;
        assert_eq!(frame.width_of(header), before, "at {width}");
        let edge = |selector: &str| {
            let el = frame.query(selector).expect("an element");
            el.get_bounding_client_rect()
        };
        let card = edge(".murmure-invite-link");
        assert!(card.top() >= edge(header).bottom() - 1.0, "at {width}");
        assert!(card.left() >= 0.0 && card.right() <= f64::from(width));
        assert!(edge(".ambre-content").top() >= card.bottom(), "at {width}");
        frame.relay.pane.set(MurmurePane::channel(acme.board));
        leptos::task::tick().await;
        assert!(frame.query(".murmure-invite-link").is_none(), "at {width}");
        frame.invite_link.set(link);
        let long = MurmureEvent::Named {
            name: Some(name("the hiring of the year and its many interviews")),
        };
        frame
            .absorb(UiEvent::Channel {
                channel_id: acme.board,
                event: long,
            })
            .await;
        leptos::task::tick().await;
        assert!(
            edge(".murmure-invite-toggle").top() < edge(header).bottom(),
            "beside the name, at {width}"
        );
        frame.click(".murmure-invite-toggle").await;
        let picker = edge(".murmure-invite-picker");
        let (x, y) = (picker.left() + 8.0, picker.bottom() - 4.0);
        let page = frame.frame.content_document().unwrap();
        let over = page.element_from_point(x as f32, y as f32);
        assert!(
            over.is_some_and(|el| el.closest(".murmure-invite-picker").unwrap().is_some()),
            "nothing covers the list, at {width}"
        );
        frame.click(".murmure-invite-toggle").await;
        frame.click(".murmure-invite-link-close").await;
        assert!(frame.query(".murmure-invite-link").is_none());
    }
}

/// The direct message of `acme`, of Alice and Bob, listed with `left` as those
/// who left it. Answers Bob too.
async fn direct_of_two(acme: &Acme, frame: &Frame, gone: bool) -> (Id<User>, Id<User>) {
    let (alice, members) = alice_and_bob(acme);
    let UiEvent::Space {
        event: SpaceEvent::Members { members: rows },
        ..
    } = &members
    else {
        panic!("the members of the space");
    };
    let bob = rows[1].user_id;
    let session = UiEvent::Rest {
        id: Some(ambre_bus::next_request()),
        evt: ambre_bus::RestEvent::SessionReady {
            user_id: alice,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Alice Martin")
                .unwrap(),
            email: ambre_core::Email::from("alice@test.local"),
        },
    };
    frame.absorb(session).await;
    frame.absorb(members).await;
    let mut listing = acme.members(&[]);
    if let UiEvent::MemberChannels { peers, .. } = &mut listing {
        *peers = vec![DirectPeers {
            channel_id: acme.direct,
            names: vec![ambre_core::Validated::<ambre_core::DisplayName>::parse("Bob").unwrap()],
            left: if gone { vec![bob] } else { Vec::new() },
        }];
    }
    frame.absorb(listing).await;
    (alice, bob)
}

/// The members of the direct message of `acme`, as its open lists them.
fn direct_members(acme: &Acme, users: &[Id<User>]) -> UiEvent {
    let row = |user_id: &Id<User>| ambre_bus::MemberInfo {
        user_id: *user_id,
        ..channel_member(
            "Someone",
            ambre_bus::Role::Editor,
            ambre_bus::MemberStanding::Verified,
        )
    };
    UiEvent::Channel {
        channel_id: acme.direct,
        event: MurmureEvent::Members {
            members: users.iter().map(row).collect(),
        },
    }
}

/// The controls of the header that need somebody else to read the channel.
const TO_OTHERS: [&str; 3] = [
    ".murmure-invite-toggle",
    ".murmure-call-start",
    ".murmure-search-toggle",
];

/// `MURMURE-990`: a direct message everybody else left keeps their name with a
/// mark, in the sidebar and in the header. A line takes the place of the
/// composer, and writes to who left. The relay says so at the start, and an open
/// channel learns it on the spot. Someone back in it gives the composer back.
///
/// `MURMURE-1006`: it offers no invite, no call and no search meanwhile.
#[wasm_bindgen_test]
async fn a_direct_message_everybody_left_takes_no_message() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let (alice, bob) = direct_of_two(&acme, &frame, true).await;
    assert_eq!(frame.texts(".murmure-entry .murmure-left"), ["left"]);
    frame.select("Bob").await;
    leptos::task::tick().await;
    assert_eq!(frame.texts(".murmure-channel-name"), ["Bob"]);
    assert_eq!(
        frame.texts(".murmure-channel-title .murmure-left"),
        ["left"]
    );
    let line = frame.texts(".murmure-alone p").concat();
    assert!(line.contains("Nobody else is here"), "{line}");
    assert!(frame.query(".murmure-composer-bar").is_none());
    let offered = |frame: &Frame| TO_OTHERS.map(|control| frame.query(control).is_some());
    assert_eq!(offered(&frame), [false; 3]);
    assert_eq!(frame.texts(".murmure-write-to"), ["Message Bob"]);
    frame.click(".murmure-write-to").await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent.last(),
            Some(LogicCommand::Rest { cmd: ambre_bus::RestCommand::FetchMemberKey { user_id }, .. })
                if *user_id == bob
        ),
        "{sent:?}"
    );

    frame.absorb(direct_members(&acme, &[alice, bob])).await;
    leptos::task::tick().await;
    assert!(frame.query(".murmure-alone").is_none());
    assert!(frame.query(".murmure-composer-bar").is_some());
    assert!(frame.query(".murmure-left").is_none());
    assert_eq!(offered(&frame), [true; 3]);
    frame.absorb(direct_members(&acme, &[alice])).await;
    leptos::task::tick().await;
    assert_eq!(frame.texts(".murmure-write-to"), ["Message Bob"]);
    frame.select("general").await;
    leptos::task::tick().await;
    assert!(frame.query(".murmure-alone").is_none(), "that one alone");
}

/// `MURMURE-990`: a page that just loaded shows the direct message before it
/// knows the members of the spaces. The way to write to who left comes with them.
#[wasm_bindgen_test]
async fn the_way_to_write_to_who_left_comes_with_the_members() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let (_, bob) = direct_of_two(&acme, &frame, true).await;
    let (_, mut members) = alice_and_bob(&acme);
    let mut nobody = members.clone();
    for (event, known) in [(&mut members, true), (&mut nobody, false)] {
        let UiEvent::Space {
            event: SpaceEvent::Members { members },
            ..
        } = event
        else {
            panic!("the members of the space");
        };
        members[1].user_id = bob;
        members.retain(|_| known);
    }
    frame.absorb(nobody).await;
    frame.select("Bob").await;
    leptos::task::tick().await;
    assert!(frame.query(".murmure-alone").is_some());
    assert!(frame.query(".murmure-write-to").is_none());
    frame.absorb(members).await;
    leptos::task::tick().await;
    assert_eq!(frame.texts(".murmure-write-to"), ["Message Bob"]);
}

/// `MURMURE-992`: the menu of a direct message names it, from the name it has. A
/// name too long stays in the field with the reason. An empty one takes the
/// name away. A named one keeps its people in sight, in the header.
#[wasm_bindgen_test]
async fn a_direct_message_is_named_from_its_menu() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    direct_of_two(&acme, &frame, false).await;
    frame.right_click("Bob").await;
    assert_eq!(
        frame.acts(),
        [
            "Members",
            "Name this conversation...",
            "Notifications... Every message",
            "Hide",
            "Leave conversation..."
        ]
    );
    let submit = ".murmure-name-direct button[type=\"submit\"]";
    let field = ".murmure-name-direct .murmure-new-channel-field";
    frame.click("[data-act=\"name\"]").await;
    leptos::task::tick().await;
    assert_eq!(
        frame.relay.pane.get_untracked().shown_channel(),
        Some(acme.direct),
        "the engine names an open channel"
    );
    let input: web_sys::HtmlInputElement = frame.query(field).unwrap().dyn_into().unwrap();
    assert_eq!(
        (input.value(), input.placeholder()),
        (String::new(), "Bob".to_owned())
    );
    let before = frame.sent.get_untracked().len();
    frame.type_into(field, &"a".repeat(5000)).await;
    frame.click(submit).await;
    assert_eq!(frame.sent.get_untracked().len(), before);
    assert_eq!(
        frame.texts(".murmure-name-direct [role=\"alert\"]"),
        ["This name is too long."]
    );
    let named = |frame: &Frame| match frame.sent.get_untracked().last() {
        Some(LogicCommand::Channel {
            channel_id,
            command: ambre_murmure::message::MurmureCommand::Name { name },
        }) if *channel_id == acme.direct => name.as_ref().map(|name| name.as_str().to_owned()),
        other => panic!("a name to write: {other:?}"),
    };
    type_then_enter(&frame, field, " Lunch ");
    assert_eq!(named(&frame).as_deref(), Some("Lunch"));

    frame
        .absorb(UiEvent::Channel {
            channel_id: acme.direct,
            event: MurmureEvent::Named {
                name: Some(name("Lunch")),
            },
        })
        .await;
    assert_eq!(frame.texts(".murmure-channel-name"), ["Lunch"]);
    assert_eq!(frame.texts(".murmure-channel-topic"), ["Bob"]);
    frame.click(".murmure-channel-menu-toggle").await;
    frame.click("[data-act=\"name\"]").await;
    leptos::task::tick().await;
    let input: web_sys::HtmlInputElement = frame.query(field).unwrap().dyn_into().unwrap();
    assert_eq!(input.value(), "Lunch");
    frame.type_into(field, "").await;
    frame.click(submit).await;
    assert_eq!(named(&frame), None);
}

/// A category of the space of `acme`, as its catalogue lists it.
fn category(text: &str) -> ambre_murmure::message::CategoryView {
    ambre_murmure::message::CategoryView {
        id: Id::mint(),
        name: name(text),
        position: ambre_bus::Rank::FIRST,
    }
}

impl Acme {
    /// The catalogue an owner reads, with `categories`. `placing` is what it
    /// lists for the channel `general`.
    fn catalogue_with(
        &self,
        categories: Vec<ambre_murmure::message::CategoryView>,
        placing: ambre_murmure::message::ChannelPlacing,
    ) -> UiEvent {
        let mut ev = self.catalogue_as(ambre_bus::Role::Owner);
        let general = self.general;
        if let UiEvent::Space {
            event:
                ambre_murmure::message::SpaceEvent::Catalogue {
                    categories: held,
                    channels,
                    ..
                },
            ..
        } = &mut ev
        {
            *held = categories;
            let entry = channels.iter_mut().find(|e| e.channel_id == general);
            let entry = entry.expect("general is listed");
            (entry.topic, entry.category) = (placing.topic, placing.category);
        }
        ev
    }
}

/// `MURMURE-995`, `MURMURE-996`: the menu of a public channel gives it a topic
/// and a new category, after the last one of the list. The page says where the
/// channel went once its sidebar shows it there, and not before.
#[wasm_bindgen_test]
async fn a_public_channel_gets_its_topic_and_a_new_category_from_its_menu() {
    use ambre_murmure::message::{ChannelPlacing, SpaceCommand};
    let acme = Acme::new();
    let frame = acme.frame().await;
    let product = category("Product");
    let bare = acme.catalogue_with(vec![product.clone()], ChannelPlacing::default());
    frame.absorb(bare.clone()).await;
    frame.right_click("general").await;
    frame.click("[data-act=\"place\"]").await;
    leptos::task::tick().await;
    assert_eq!(
        frame.texts(".murmure-placing :is(h2, .murmure-create-hint)"),
        [
            "Topic and category of #general",
            "Everyone in Acme sees both."
        ]
    );
    frame.click(".murmure-placing .ambre-select-trigger").await;
    assert_eq!(
        frame.texts(".murmure-placing .ambre-select-option"),
        ["Product", "No category", "New category..."]
    );
    assert!(frame.query(".murmure-placing-category").is_none());
    // The dialog neither moves the list away from its field nor cuts it.
    let new = frame
        .query(".murmure-placing .ambre-select-option:last-child")
        .unwrap();
    let (r, field) = (
        new.get_bounding_client_rect(),
        frame
            .query(".murmure-placing .ambre-select-trigger")
            .unwrap()
            .get_bounding_client_rect(),
    );
    let aside = r.x() - field.x();
    assert!(
        r.y() > field.bottom() && (0.0..16.0).contains(&aside),
        "the list starts at the left edge of its field: {aside}"
    );
    let under = frame.inner.element_from_point(
        (r.x() + r.width() / 2.0) as f32,
        (r.y() + r.height() / 2.0) as f32,
    );
    assert!(
        under.is_some_and(|el| new.contains(Some(&el))),
        "a press lands on the last choice"
    );
    frame
        .click(".murmure-placing .ambre-select-option:last-child")
        .await;
    leptos::task::tick().await;
    let submit = ".murmure-placing button[type=\"submit\"]";
    let refused = |frame: &Frame| {
        let button: web_sys::HtmlButtonElement = frame.query(submit).unwrap().dyn_into().unwrap();
        button.disabled()
    };
    assert!(refused(&frame), "the new category has no name");
    let topic = ".murmure-placing-topic";
    frame.type_into(topic, &"a".repeat(200)).await;
    frame.type_into(".murmure-placing-category", "Brand").await;
    assert_eq!(
        frame.texts(".murmure-placing [role=\"alert\"]"),
        ["This topic is too long."]
    );
    assert!(refused(&frame));
    frame.type_into(topic, " Final reviews ").await;
    frame.sent.set(Vec::new());
    type_then_enter(&frame, ".murmure-placing-category", "Brand");
    leptos::task::tick().await;
    let sent = frame.sent.get_untracked();
    let [
        LogicCommand::Space {
            space_id: first,
            command:
                SpaceCommand::AddCategory {
                    category_id,
                    name: named,
                    position,
                },
        },
        LogicCommand::Space {
            space_id: second,
            command:
                SpaceCommand::PlaceChannel {
                    channel_id,
                    placing,
                },
        },
    ] = sent.as_slice()
    else {
        panic!("a category, then the place of the channel: {sent:?}");
    };
    assert_eq!(
        (*first, *second, *channel_id),
        (acme.space, acme.space, acme.general)
    );
    assert_eq!(named.as_str(), "Brand");
    assert_eq!(*position, ambre_bus::Rank::FIRST.next());
    assert_eq!(placing.category, Some(*category_id));
    assert_eq!(
        placing.topic.as_ref().map(ambre_core::Validated::as_str),
        Some("Final reviews")
    );

    let toasts = ambre_chrome::Toasts::new();
    let host = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&host).unwrap();
    let mount: web_sys::HtmlElement = host.clone().dyn_into().unwrap();
    let _notices = mount_to(
        mount,
        move || view! { <ambre_chrome::ToastHost toasts=toasts /> },
    );
    let brand = ambre_murmure::message::CategoryView {
        id: *category_id,
        name: named.clone(),
        position: *position,
    };
    let held = vec![product, brand];
    let created = acme.catalogue_with(held.clone(), ChannelPlacing::default());
    let placed = acme.catalogue_with(held, placing.clone());
    for (ev, said) in [(bare, 0), (created, 0), (placed.clone(), 1), (placed, 1)] {
        frame.absorb(ev.clone()).await;
        ambre_murmure::chrome::notify_placed(toasts, frame.relay, &ev);
        leptos::task::tick().await;
        let shown = host.query_selector_all(".ambre-toast-spoken").unwrap();
        assert_eq!(shown.length(), said);
        if let Some(shown) = shown.item(0) {
            let words = shown.text_content().unwrap_or_default();
            assert_eq!(words, "#general is now in Brand.");
        }
    }
    frame.select("general").await;
    assert_eq!(frame.texts(".murmure-channel-topic"), ["Final reviews"]);
}

/// `MURMURE-995`, `MURMURE-997`: an editor of a private channel places it in a
/// category the space has, and is offered no new one. The dialog opens the
/// channel, and shows what its `meta` holds. The entry keeps its lock there.
#[wasm_bindgen_test]
async fn a_private_channel_is_placed_among_the_categories_of_its_space() {
    use ambre_murmure::message::{ChannelPlacing, MurmureCommand};
    let acme = Acme::new();
    let frame = acme.frame().await;
    let product = category("Product");
    let bare = acme.catalogue_with(vec![product.clone()], ChannelPlacing::default());
    frame.absorb(bare).await;
    let (alice, members) = alice_and_bob(&acme);
    let session = UiEvent::Rest {
        id: Some(ambre_bus::next_request()),
        evt: ambre_bus::RestEvent::SessionReady {
            user_id: alice,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Alice").unwrap(),
            email: ambre_core::Email::from("alice@test.local"),
        },
    };
    frame.absorb(session).await;
    frame.absorb(members).await;
    let on_board = |event| UiEvent::Channel {
        channel_id: acme.board,
        event,
    };
    let topic = ambre_core::Validated::<ambre_bus::ChannelTopic>::parse("Hiring plan").unwrap();
    let mine = ambre_bus::MemberInfo {
        user_id: alice,
        ..channel_member(
            "Alice",
            ambre_bus::Role::Editor,
            ambre_bus::MemberStanding::Verified,
        )
    };
    let placed = |category| ChannelPlacing {
        topic: Some(topic.clone()),
        category,
    };
    for event in [
        MurmureEvent::Named {
            name: Some(name("leadership")),
        },
        MurmureEvent::Members {
            members: vec![mine],
        },
    ] {
        frame.absorb(on_board(event)).await;
    }
    // No entry that would do nothing, before both are read.
    frame.right_click("leadership").await;
    assert!(frame.query("[data-act=\"leave\"]").is_some());
    assert!(frame.query("[data-act=\"place\"]").is_none());
    let read = MurmureEvent::Placed {
        placing: placed(None),
    };
    frame.absorb(on_board(read)).await;
    frame.right_click("leadership").await;
    frame.click("[data-act=\"place\"]").await;
    leptos::task::tick().await;
    assert_eq!(
        frame.relay.pane.get_untracked().shown_channel(),
        Some(acme.board)
    );
    assert_eq!(frame.texts(".murmure-channel-topic"), ["Hiring plan"]);
    let words = frame.texts(".murmure-placing :is(h2, .murmure-create-who)");
    assert_eq!(words[0], "Topic and category of leadership");
    assert!(
        words[1].starts_with("Only the members of leadership see its topic and its category."),
        "{words:?}"
    );
    let input: web_sys::HtmlInputElement = frame
        .query(".murmure-placing-topic")
        .unwrap()
        .dyn_into()
        .unwrap();
    assert_eq!(input.value(), "Hiring plan");
    frame.click(".murmure-placing .ambre-select-trigger").await;
    assert_eq!(
        frame.texts(".murmure-placing .ambre-select-option"),
        ["Product", "No category"]
    );
    frame
        .click(".murmure-placing .ambre-select-option:first-child")
        .await;
    frame.sent.set(Vec::new());
    frame
        .click(".murmure-placing button[type=\"submit\"]")
        .await;
    let sent = frame.sent.get_untracked();
    let [
        LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::Place { placing },
        },
    ] = sent.as_slice()
    else {
        panic!("one write, to the channel alone: {sent:?}");
    };
    assert_eq!(*channel_id, acme.board);
    assert_eq!(*placing, placed(Some(product.id)));

    frame
        .absorb(on_board(MurmureEvent::Placed {
            placing: placing.clone(),
        }))
        .await;
    let entry = frame.entry("leadership");
    let group = entry.closest(".murmure-section").unwrap().unwrap();
    assert!(group.text_content().unwrap().contains("Product"));
    let lock = entry.query_selector(".murmure-entry-icon[data-kind=\"private\"]");
    assert!(lock.unwrap().is_some(), "it keeps its lock");
}

/// `MURMURE-991`: the menu of a direct message asks the shell to leave it, once it
/// is open. The page then says that it went, and writes to the same person. It
/// offers no invite, no call and no search (`MURMURE-1006`).
#[wasm_bindgen_test]
async fn the_page_of_a_left_direct_message_writes_to_the_same_person() {
    let acme = Acme::new();
    let frame = acme.frame().await;
    let (alice, bob) = direct_of_two(&acme, &frame, false).await;
    frame.right_click("Bob").await;
    frame.click("[data-act=\"leave\"]").await;
    assert_eq!(
        frame.relay.parting.get_untracked(),
        Some(Parting::LeaveDirect {
            channel: acme.direct,
            name: "Bob".to_owned(),
        })
    );
    frame.absorb(direct_members(&acme, &[alice, bob])).await;
    frame
        .absorb(UiEvent::Channel {
            channel_id: acme.direct,
            event: MurmureEvent::Left,
        })
        .await;
    assert_eq!(
        frame.texts(".murmure-gone :is(h2, p)"),
        [
            "You left the conversation",
            "Write to Bob again and a new one starts, with an empty history."
        ]
    );
    assert!(
        frame.query(".murmure-pins-control").is_none(),
        "no channel shows, so no pins"
    );
    assert!(
        frame.query(".murmure-channel-tools[hidden]").is_some(),
        "no rule beside nothing"
    );
    for control in TO_OTHERS {
        assert!(frame.query(control).is_none(), "{control}");
    }
    assert!(
        !frame
            .texts(".murmure-entry-name")
            .contains(&"Bob".to_owned())
    );
    frame.click(".murmure-gone .murmure-write-to").await;
    let sent = frame.sent.get_untracked();
    assert!(
        matches!(
            sent.last(),
            Some(LogicCommand::Rest { cmd: ambre_bus::RestCommand::FetchMemberKey { user_id }, .. })
                if *user_id == bob
        ),
        "{sent:?}"
    );
}
