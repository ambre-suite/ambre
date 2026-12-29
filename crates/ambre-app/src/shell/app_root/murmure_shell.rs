//! A Murmure page lays its own regions out around the canvas, in place of
//! the document chrome.

use super::*;

/// The shell of a Murmure page: its channel list, its channel and its thread
/// (the Murmure layout spec). The pane names the region in focus, and the
/// command bar holds the channel header. No formula bar, tabs or status bar:
/// each row is absent.
#[component]
pub(crate) fn MurmureShell(
    /// The pane, the sidebar, and the channels this page opened.
    relay: MurmureRelay,
    /// Carries what the channel list asks of the Logic thread.
    send: Callback<ambre_murmure::message::LogicCommand>,
    /// Runs a command of the table, as the menu of a message does.
    on_command: Callback<StaticKey<Commands>>,
    /// The last invite into a space, whose link the toolbar shows
    /// (`SYNC-245`).
    invite_link: RwSignal<Option<InviteLink>>,
    /// Where the call bubble and the mark bar publish what they cover
    /// (`CHROME-171`).
    cover: RwSignal<ambre_client_core::cover::Cover>,
    /// Whether the sidebar shows its channels, as the account keeps it (the Murmure layout spec). Open
    /// and kept for the page when unset.
    #[prop(optional)]
    sidebar_open: Option<RwSignal<ambre_chrome::Openness>>,
    /// The side of the context panel, as the account keeps it. The call bubble avoids it while
    /// the member follows a presenter (the Murmure calls spec, section 3). The right side when
    /// unset.
    #[prop(optional)]
    panel_side: Option<Signal<ambre_client_core::PanelSide>>,
    /// The level and the visibility of each channel, as the account keeps them
    /// (`SETTINGS-068`). The sidebar mutes and hides nothing when unset.
    #[prop(optional)]
    channel_prefs: Option<Signal<ambre_client_core::ChannelPrefs>>,
    /// Carries a mute, a hide or a show to the account. The header offers none
    /// when unset (the Murmure sidebar spec, mute and hide).
    #[prop(optional)]
    on_setting: Option<Callback<ambre_client_core::SettingChange>>,
    /// The window the shell lays out in, whose width the channel header reads. The page's own
    /// when unset.
    #[prop(optional)]
    window: Option<web_sys::Window>,
    /// The shared header.
    children: ChildrenFn,
) -> impl IntoView {
    // A desktop docks a thread beside its channel, so the channel header drops its back
    // there (`MURMURE-786`).
    let width = window
        .or_else(web_sys::window)
        .map(crate::host::window_width_signal)
        .map_or_else(
            || Signal::stored(ambre_murmure::ui::view::WindowWidth::Narrow),
            Signal::from,
        );
    let panel_side = panel_side.unwrap_or_else(|| Signal::stored(Default::default()));
    let pane = relay.pane;
    let sidebar_open = sidebar_open.unwrap_or_else(|| RwSignal::new(ambre_chrome::Openness::Open));
    // The sidebar reads each mute and hide as the account answers them: the view writes none
    // back (`MURMURE-275`, `MURMURE-280`).
    if let Some(prefs) = channel_prefs {
        Effect::new(move |_| {
            let prefs = prefs.get();
            relay.sidebar.update(|s| s.set_prefs(prefs));
        });
    }
    // The link belongs to the channel it was asked in, so another channel puts it away
    // (`SYNC-435`).
    let shown = Memo::new(move |_| pane.get().shown_channel());
    Effect::new(move |before: Option<Option<_>>| {
        let now = shown.get();
        if before.is_some_and(|before| before != now) {
            invite_link.set(None);
        }
        now
    });
    // The page holds the call, and the header reads its phase (the Murmure calls spec).
    let call_phase = Signal::from(crate::call::phase());
    view! {
        <AppShell
            focus=Signal::derive(move || relay.focus())
            panel_open=Signal::derive(move || ambre_murmure::chrome::panel_open(pane.get()))
            sidebar_open=sidebar_open
        >
            <Header slot>{children()}</Header>
            <Toolbar slot>
                <ChannelHeader pane=pane relay=relay width=width>
                    <CallBar pane=pane phase=call_phase relay=relay />
                    {on_setting.map(|on_setting| view! {
                        <ChannelQuiet relay=relay send=send on_setting=on_setting />
                    })}
                </ChannelHeader>
                <RingAlert relay=relay />
                <InviteControl relay=relay send=send />
                <MurmureInviteLink link=invite_link />
                <MessageSearch relay=relay send=send />
            </Toolbar>
            <Sidebar slot label=ambre_chrome::commands::tr!("Channels")>
                <SpaceList relay=relay send=send />
                <ChannelList
                    relay=relay
                    send=send
                    on_setting=on_setting
                    in_call=Signal::derive(|| crate::call::where_from().get().map(|(channel, _)| channel))
                />
                <PhoneTabs relay=relay />
            </Sidebar>
            // The controls of the channel's composer, over the foot of its
            // frame (the Murmure composer spec, the frame).
            <CanvasOverlay slot>
                // A filled call of a phone lays its round controls in place of the composer.
                <super::super::call_bar::PhoneCallControls pane=pane phase=call_phase relay=relay />
                <super::super::composer_bar::ComposerBar relay=relay region=ambre_murmure::Region::Channel />
                <super::super::composer_bar::CapLine relay=relay />
                <SpaceReady relay=relay />
                <ChannelReady relay=relay />
                <GonePage relay=relay send=send />
                <DirectAlone relay=relay send=send region=ambre_murmure::Region::Channel />
                <LinkPage relay=relay send=send />
            </CanvasOverlay>
            <Panel slot label=Signal::derive(move || ambre_murmure::chrome::panel_label(pane.get()).to_owned())>
                <Show
                    when=move || {
                        matches!(pane.get(), MurmurePane::Members { .. } | MurmurePane::Pins { .. })
                    }
                    // The thread is a canvas of its own, in the panel's cell
                    // (the Murmure message list spec). Its header sits over
                    // it, and the controls of its composer over its foot.
                    // The host binds the canvas by id.
                    fallback=move || view! {
                        <ThreadHeader pane=pane relay=relay />
                        <div class="murmure-thread-body">
                            <CanvasCell id=crate::host::THREAD_CANVAS label=ambre_chrome::commands::tr!("Thread") />
                            <super::super::composer_bar::ComposerBar relay=relay region=ambre_murmure::Region::Thread />
                            <DirectAlone relay=relay send=send region=ambre_murmure::Region::Thread />
                        </div>
                    }
                >
                    <Show
                        when=move || matches!(pane.get(), MurmurePane::Pins { .. })
                        fallback=move || view! { <MemberList relay=relay send=send /> }
                    >
                        <PinList relay=relay send=send width=width />
                    </Show>
                </Show>
            </Panel>
        </AppShell>
        // Outside the header and the sidebar, which a phone hides in turn.
        {on_setting.map(|on_setting| view! {
            <ChannelMenu relay=relay send=send on_setting=on_setting />
        })}
        // The screen that creates or joins a space, outside the sidebar a phone hides.
        <SpaceScreen
            relay=relay
            send=send
            now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
        />
        // The view stamps a creation: the Logic thread reads no clock.
        <NewChannelDialog
            relay=relay
            send=send
            now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
        />
        <DirectNameDialog relay=relay send=send />
        <PlacingDialog relay=relay send=send />
        // The view stamps the deletion: the Logic thread reads no clock.
        <DeleteConfirm
            relay=relay
            send=send
            now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
        />
        <ChannelMentionConfirm
            relay=relay
            send=send
            now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
        />
        <UnprovenThreadsConfirm relay=relay send=send />
        // A link whose text names another host opens on the user's yes alone.
        <LinkConfirm
            relay=relay
            open=Callback::new(|address: ambre_core::LinkUrl| crate::host::open_address(&address))
        />
        <LinkTarget relay=relay />
        // The view stamps a reaction, as it stamps a deletion.
        <EmojiPicker
            relay=relay
            send=send
            now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
        />
        <KeyList relay=relay />
        <CallFloat pane=pane phase=call_phase relay=relay cover=cover panel_side=panel_side />
        <FollowBanner relay=relay cover=cover />
        <MentionPanel relay=relay />
        <MarkBarPanel relay=relay cover=cover />
        <MessageBar relay=relay on_command=on_command />
    }
}
