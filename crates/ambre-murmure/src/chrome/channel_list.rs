//! The channel list of the sidebar, its sections and entries, and the tabs
//! of the phone layout.

use super::MurmureRelay;
use super::new_channel::open_label;
use crate::message::LogicCommand;
use crate::ui::channel_form_state::Reach;
use crate::{
    Activity, DrawnSection, Folding, HiddenMark, Kept, PhoneTab, RequestRow, SidebarEntry,
    SidebarGroup, SidebarSection,
};
use ambre_bus::{Authored, ChannelPlace, DirectAnswer, Instant};
use ambre_chrome::Show;
use ambre_client_core::{ChannelVisibility, SettingChange};
use ambre_core::StaticKey;
use ambre_core::id::{Channel, Id, Space, User};
use ambre_core::index::Pos;
use ambre_core::{Css, Px, Validated};
use leptos::prelude::*;

/// The channel list of the sidebar, one section per group (`MURMURE-163`,
/// `MURMURE-164`). An entry shows the mark of its channel, or its counts
/// once known (`MURMURE-165`). Selecting one goes through the relay, and
/// `send` carries what the relay answers. `in_call` names the channel of the
/// call the page is in, whose entry shows no line under it (`MURMURE-763`).
/// `on_setting` carries to the account the show of a channel the user hid.
#[component]
pub fn ChannelList(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    #[prop(optional, into)] in_call: Option<Signal<Option<Id<Channel>>>>,
    #[prop(optional_no_strip)] on_setting: Option<Callback<SettingChange>>,
) -> impl IntoView {
    let in_call = in_call.unwrap_or_else(|| Signal::stored(None));
    let heads = relay.space_heads();
    let shown_space = relay.shown_space();
    let sections = Memo::new(move |_| {
        let space = shown_space.get();
        let tab = relay.tab.get();
        let shown = relay.pane.get().shown_channel();
        let sections: Vec<SidebarSection> = relay
            .narrowing
            .get()
            .narrow(relay.sidebar.with(|s| s.sections_to_draw(space)), shown)
            .into_iter()
            .filter(|section| tab.keeps(section.group))
            .collect();
        relay.folds.with(|folds| {
            relay
                .calls
                .with(|calls| crate::fold(sections, folds, Kept { shown, calls }))
        })
    });
    view! {
        <nav class="murmure-channel-list" aria-label=ambre_commands::tr!("Channels")>
            <RequestList relay=relay send=send />
            {move || {
                sections
                    .get()
                    .into_iter()
                    .map(|section| {
                        // The `+` of a category head, for the owner and the editors of its space
                        // (`MURMURE-847`).
                        // The channels to join are public channels of the space shown, so their
                        // head offers it too: a member who joined none still creates one.
                        // Every member creates a private channel, a viewer too (`MURMURE-972`).
                        let (space, reach) = match section.section.group {
                            SidebarGroup::Category { space, .. } => (Some(space), Reach::Public),
                            SidebarGroup::ToJoin => (shown_space.get_untracked(), Reach::Public),
                            SidebarGroup::Private => (shown_space.get_untracked(), Reach::Private),
                            SidebarGroup::Direct | SidebarGroup::Hidden => (None, Reach::Private),
                        };
                        let adds = space
                            .filter(|space| {
                                heads.with(|h| h.iter().any(|head| {
                                    head.space == *space
                                        && (head.is_admin() || reach == Reach::Private && head.role.is_some())
                                }))
                            })
                            .map(|space| SectionAdd { space, reach });
                        section_view(relay, send, section, in_call, adds, on_setting)
                    })
                    .collect_view()
            }}
        </nav>
    }
}

/// The direct messages that wait for this user's answer, above the channels
/// (`MURMURE-901`). Each row names who asks, and offers Accept and Decline. An
/// answer on its way disables both, so a row sends one answer.
#[component]
fn RequestList(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let shown = move || relay.sidebar.with(|s| !s.requests().rows().is_empty());
    view! {
        <Show when=shown>
            <section class="murmure-section murmure-requests" data-group="requests">
                <h3 class="murmure-section-head">
                    <span class="murmure-section-title">
                        <span class="murmure-section-name">{ambre_commands::tr!("Requests")}</span>
                    </span>
                </h3>
                <ul>
                    {move || {
                        relay
                            .sidebar
                            .with(|s| s.requests().rows().to_vec())
                            .into_iter()
                            .map(|row| request_view(relay, send, row))
                            .collect_view()
                    }}
                </ul>
            </section>
        </Show>
    }
}

/// One request row: the avatar and the words of who asks, then the two answers.
fn request_view(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    row: RequestRow,
) -> impl IntoView {
    let channel = row.request.channel_id;
    let colour = ambre_draw::peer_rgb(&row.request.from);
    let name = row.request.from_name.as_str().to_owned();
    let title = crate::request_title(&row.request.from_name);
    let hint = title.clone();
    let busy = row.answering.is_some();
    let answer = move |answer: DirectAnswer| {
        if let Some(command) = relay.answer_request(channel, answer) {
            send.run(command);
        }
    };
    view! {
        <li class="murmure-request">
            <span class="murmure-entry murmure-request-who">
                {avatar_view(&name, Signal::stored(Some(row.request.from)), move || Some(colour), StaticKey::new("murmure-entry-avatar"))}
                <span class="murmure-entry-name" title=hint>{title}</span>
            </span>
            <span class="murmure-request-answers">
                <button
                    r#type="button"
                    class="ambre-btn-primary murmure-request-accept"
                    disabled=busy
                    on:click=move |_| answer(DirectAnswer::Accept)
                >
                    {ambre_commands::tr!("Accept")}
                </button>
                <button
                    r#type="button"
                    class="ambre-btn-secondary murmure-request-decline"
                    disabled=busy
                    on:click=move |_| answer(DirectAnswer::Decline)
                >
                    {ambre_commands::tr!("Decline")}
                </button>
            </span>
        </li>
    }
}

/// The bar of tabs on the bottom edge of the channel list of a phone (`MURMURE-715`). The
/// stylesheet shows it under the phone width, on the channel list alone (`MURMURE-716`). A tab
/// shows its view, and nothing leaves the page (`MURMURE-717`, `MURMURE-718`).
#[component]
pub fn PhoneTabs(relay: MurmureRelay) -> impl IntoView {
    let choices = PhoneTab::ALL
        .into_iter()
        .map(|tab| ambre_chrome::ChoiceView::text(tab.label()))
        .collect();
    let selected = Signal::derive(move || {
        let tab = relay.tab.get();
        PhoneTab::ALL
            .iter()
            .position(|t| *t == tab)
            .map(Pos::<ambre_chrome::ChoiceRow>::from_usize)
    });
    let on_pick = Callback::new(move |p: Pos<ambre_chrome::ChoiceRow>| {
        if let Some(tab) = p.to_index().and_then(|i| PhoneTab::ALL.get(i)) {
            relay.choose_tab(*tab);
        }
    });
    view! {
        <nav class="murmure-tabs" aria-label="Murmure">
            <ambre_chrome::SegmentBar label=ambre_commands::tr!("Murmure views") choices=choices selected=selected on_pick=on_pick />
        </nav>
    }
}

/// What the chrome calls a group of the sidebar, and an entry with no name.
#[derive(Clone, Copy)]
pub(super) struct GroupWords {
    /// The word of the group in the markup.
    word: &'static str,
    /// The title of a section with none of its own.
    title: &'static str,
    /// The hint of an entry in the palette.
    pub(super) hint: &'static str,
    /// The label of an entry nothing named yet.
    pub(super) unnamed: &'static str,
}

impl GroupWords {
    pub(super) fn of(group: SidebarGroup) -> Self {
        let (word, title, hint) = match group {
            SidebarGroup::Category { .. } => (
                "category",
                ambre_commands::tr!("Channels"),
                ambre_commands::tr!("Channel"),
            ),
            SidebarGroup::Private => (
                "private",
                ambre_commands::tr!("Private"),
                ambre_commands::tr!("Private channel"),
            ),
            SidebarGroup::Direct => (
                "direct",
                ambre_commands::tr!("Direct messages"),
                ambre_commands::tr!("Direct message"),
            ),
            SidebarGroup::ToJoin => (
                "to-join",
                ambre_commands::tr!("To join"),
                ambre_commands::tr!("To join"),
            ),
            SidebarGroup::Hidden => (
                "hidden",
                ambre_commands::tr!("Hidden"),
                ambre_commands::tr!("Hidden channel"),
            ),
        };
        let unnamed = match group {
            SidebarGroup::Direct => ambre_commands::tr!("Direct message"),
            _ => ambre_commands::tr!("Private channel"),
        };
        Self {
            word,
            title,
            hint,
            unnamed,
        }
    }
}

/// What starts an entry: a hash, a lock, or the avatar of the other member
/// (`MURMURE-759`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    Public,
    Private,
    Direct,
}

impl EntryKind {
    /// What `place` gives. A channel to join has no place yet, and is public.
    fn of(place: Option<ChannelPlace>) -> Self {
        match place {
            None | Some(ChannelPlace::Public(_)) => Self::Public,
            Some(ChannelPlace::Private(_)) => Self::Private,
            Some(ChannelPlace::Direct) => Self::Direct,
        }
    }

    /// The word the stylesheet draws the icon of.
    fn word(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Private => "private",
            Self::Direct => "direct",
        }
    }
}

/// What the `+` of a head creates: a channel of its space, public or private.
#[derive(Clone, Copy)]
struct SectionAdd {
    /// The space of the group.
    space: Id<Space>,
    /// What the dialog opens on.
    reach: Reach,
}

fn section_view(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    drawn: DrawnSection,
    in_call: Signal<Option<Id<Channel>>>,
    adds: Option<SectionAdd>,
    on_setting: Option<Callback<SettingChange>>,
) -> impl IntoView {
    let DrawnSection {
        section,
        folding,
        hidden,
        mark,
    } = drawn;
    let GroupWords {
        word,
        title: fallback,
        unnamed,
        ..
    } = GroupWords::of(section.group);
    let title = section
        .title
        .map_or_else(|| fallback.to_owned(), Validated::into_string);
    let group = section.group;
    // A folded group says how many channels it hides, and marks one with activity
    // (`MURMURE-722`).
    let summary = (folding == Folding::Folded && !hidden.is_zero()).then(|| {
        view! {
            <span class="murmure-section-hidden" aria-label=ambre_commands::trn!("{count} hidden", "{count} hidden", hidden.get())>
                {(mark == HiddenMark::Active).then(|| view! { <span class="murmure-mark"></span> })}
                {hidden.get()}
            </span>
        }
    });
    view! {
        <section class="murmure-section" data-group=word data-folded=folding.expanded()>
            <h3 class="murmure-section-head">
                <button
                    r#type="button"
                    class="murmure-section-title"
                    aria-expanded=folding.expanded()
                    on:click=move |_| relay.toggle_fold(group)
                >
                    <span class="murmure-section-chevron" aria-hidden="true"></span>
                    <span class="murmure-section-name">{title}</span>
                    {summary}
                </button>
                {adds.map(|SectionAdd { space, reach }| {
                    let label = open_label(reach);
                    view! {
                        <button
                            r#type="button"
                            class="murmure-section-add"
                            aria-label=label
                            title=label
                            aria-haspopup="dialog"
                            on:click=move |_| relay.open_new_channel(space, reach)
                        >
                            <span class="murmure-i-plus" aria-hidden="true"></span>
                        </button>
                    }
                })}
            </h3>
            <ul>
                {section
                    .entries
                    .into_iter()
                    .map(|entry| {
                        let kind = EntryKind::of(untrack(|| {
                            relay.sidebar.with(|s| s.place_of(entry.channel))
                        }));
                        let unnamed = match kind {
                            EntryKind::Direct => ambre_commands::tr!("Direct message"),
                            EntryKind::Public | EntryKind::Private => unnamed,
                        };
                        let shows = on_setting.filter(|_| group == SidebarGroup::Hidden);
                        entry_view(relay, send, entry, unnamed, kind, in_call, shows)
                    })
                    .collect_view()}
            </ul>
        </section>
    }
}

/// The avatar of a member: the picture of `user` once the page holds one, else
/// the initials on the identity colour (`MURMURE-759`, `MURMURE-690`,
/// `PROFILE-003`). A direct message reads the colour of the member of that name.
fn avatar_view<F>(
    name: &str,
    user: Signal<Option<Id<User>>>,
    colour: F,
    class: StaticKey<ambre_core::CssClasses>,
) -> impl IntoView + use<F>
where
    F: Fn() -> Option<ambre_core::Rgb> + Send + Sync + 'static,
{
    // The ink reads on the colour (`PROFILE-010`).
    let colour = Signal::derive(colour);
    let ink = move || colour.get().map(|c| c.initials_ink().to_string());
    let initials = ambre_chrome::avatar_initials(name);
    let initials = ambre_chrome::avatar_face(user, move || initials.clone());
    view! {
        <span
            class=format!("ambre-avatar {}", class.as_str())
            aria-hidden="true"
            style:background=move || colour.get().map(|c| c.to_string())
            style:color=ink
        >
            {initials}
        </span>
    }
}

/// The avatar of who calls, in the ring alert. A page that shows a document knows no member of
/// a space, so it shows the initials alone.
pub fn caller_face(
    relay: MurmureRelay,
    caller: &Validated<ambre_core::Name>,
) -> impl IntoView + use<> {
    let (named, coloured) = (caller.clone(), caller.clone());
    avatar_view(
        caller.as_str(),
        Signal::derive(move || relay.user_of_name(&named)),
        move || relay.colour_of_name(&coloured),
        StaticKey::new("murmure-ring-face"),
    )
}

fn entry_view(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    entry: SidebarEntry,
    unnamed: &'static str,
    kind: EntryKind,
    in_call: Signal<Option<Id<Channel>>>,
    shows: Option<Callback<SettingChange>>,
) -> impl IntoView {
    let channel = entry.channel;
    let current = move || (relay.pane.get().shown_channel() == Some(channel)).then_some("page");
    let named = entry.name.clone();
    let name = entry
        .name
        .map_or_else(|| unnamed.to_owned(), Validated::into_string);
    // An entry with activity sets its name in bold (`MURMURE-760`).
    let active = if entry.activity == Activity::None {
        "false"
    } else {
        "true"
    };
    let badge = match entry.activity {
        Activity::None => None,
        Activity::Some => {
            Some(view! { <span class="murmure-mark" aria-label=ambre_commands::tr!("New messages")></span> }.into_any())
        }
        // The mentions take the badge of the mention colour, the rest a plain count
        // (`MURMURE-761`).
        Activity::Count { messages, mentions } => Some(
            view! {
                {(mentions.get() > 0).then(|| view! {
                    <span class="murmure-mention-badge" aria-label=ambre_commands::tr!("Mentions")>{mentions.get()}</span>
                })}
                {(messages.get() > mentions.get()).then(|| view! {
                    <span class="murmure-count" aria-label=ambre_commands::tr!("Unread messages")>{messages.get() - mentions.get()}</span>
                })}
            }
            .into_any(),
        ),
    };
    // A muted channel shows dimmed (`MURMURE-917`).
    let muted = match entry.muting {
        ambre_client_core::Muting::Heard => "false",
        ambre_client_core::Muting::Muted => "true",
    };
    let level = entry.level.map(super::levels::word_of);
    let start = match kind {
        EntryKind::Direct => {
            let peer = named;
            let user = {
                let peer = peer.clone();
                Signal::derive(move || peer.as_ref().and_then(|peer| relay.user_of_name(peer)))
            };
            avatar_view(
                &name,
                user,
                move || peer.as_ref().and_then(|peer| relay.colour_of_name(peer)),
                StaticKey::new("murmure-entry-avatar"),
            )
            .into_any()
        }
        EntryKind::Public | EntryKind::Private => view! {
            <span class="murmure-entry-icon" data-kind=kind.word() aria-hidden="true"></span>
        }
        .into_any(),
    };
    // A live call shows a mark and the count of its participants, and no name. The entry of the
    // channel shown adds their faces, four at most, then `+N` for the others
    // (`MURMURE-689`, `MURMURE-690`).
    let call = move || {
        let seated = relay.calls.with(|c| c.of(channel).cloned())?;
        let count = seated.count().get();
        let shown = relay.pane.get().shown_channel() == Some(channel);
        let faces = shown.then(|| {
            let (shown, more) = seated.faces();
            let faces = shown
                .iter()
                .map(|member| {
                    let name = relay.member_name(*member);
                    let text = name.as_ref().map_or("", Validated::as_str).to_owned();
                    let colour = ambre_draw::peer_rgb(member);
                    avatar_view(
                        &text,
                        Signal::stored(Some(*member)),
                        move || Some(colour),
                        StaticKey::new("murmure-call-face"),
                    )
                })
                .collect_view();
            let more = (!more.is_zero()).then(|| {
                let more = more.get();
                view! {
                    <span class="murmure-call-more" aria-label=ambre_commands::trf!("{more} more in the call", more = more)>
                        {format!("+{more}")}
                    </span>
                }
            });
            view! { <span class="murmure-call-faces">{faces}</span> {more} }
        });
        Some(view! {
            <span class="murmure-call-live" aria-label=ambre_commands::trf!("Call in progress, {count} in it", count = count)>
                <span class="murmure-call-live-icon" aria-hidden="true"></span>
                // The faces and `+N` stand for the count on the channel shown (`MURMURE-689`).
                {(!shown).then(|| view! { <span class="murmure-call-live-count">{count}</span> })}
                {faces}
            </span>
        })
    };
    // Under the entry of the channel shown, a live call the page is not in reads since
    // when it runs (`MURMURE-763`).
    let since = move || {
        let shown = relay.pane.get().shown_channel() == Some(channel);
        let live = relay.calls.with(|c| c.of(channel).is_some());
        let at = relay.call_starts.with(|s| s.get(&channel).copied())?;
        (shown && live && in_call.get() != Some(channel)).then(|| view! { <CallSince at=at /> })
    };
    view! {
        <li>
            <button
                r#type="button"
                class="murmure-entry"
                data-activity=active
                data-muted=muted
                data-level=level
                aria-current=current
                on:click=move |_| {
                    if let Some(command) = relay.select(channel) {
                        send.run(command);
                    }
                }
                on:contextmenu=move |ev| {
                    if untrack(|| relay.has_menu(channel)) {
                        ev.prevent_default();
                        relay.channel_menu.set(Some(super::ChannelMenuAt {
                            channel,
                            top: Px::<Css>::new(ev.client_y() as f32),
                            left: Px::<Css>::new(ev.client_x() as f32),
                        }));
                    }
                }
            >
                {start}
                <span class="murmure-entry-name">{name}</span>
                {super::direct::left_mark(entry.company)}
                {call}
                {badge}
            </button>
            // The way back of a hidden channel, drawn with no hover
            // (`MURMURE-983`).
            {shows.map(|on_setting| view! {
                <ambre_chrome::IconButton
                    icon=icondata::LuEye
                    label=Signal::stored(ambre_commands::tr!("Show in the sidebar").to_owned())
                    look=ambre_chrome::IconLook::Ghost
                    class="murmure-entry-show"
                    on_press=Callback::new(move |()| {
                        on_setting.run(SettingChange::ChannelVisibility(channel, ChannelVisibility::Shown));
                    })
                />
            })}
            {since}
        </li>
    }
}

/// The line under the entry of the channel shown while a call runs there (`MURMURE-763`).
/// It counts the time since the call message, and ticks each second.
#[component]
fn CallSince(at: Instant<Authored>) -> impl IntoView {
    let now = RwSignal::new(js_now());
    if let Ok(handle) =
        set_interval_with_handle(move || now.set(js_now()), std::time::Duration::from_secs(1))
    {
        on_cleanup(move || handle.clear());
    }
    let clock = move || {
        let elapsed = ambre_core::TimeSpan::<ambre_core::Ms>::new(
            now.get()
                .since_epoch()
                .get()
                .saturating_sub(at.since_epoch().get()),
        );
        crate::ui::call_float::clock(elapsed.to_fractional())
    };
    view! {
        <p class="murmure-call-since">
            {ambre_commands::tr!("Call in progress")}
            " "
            <span class="murmure-call-since-clock">{clock}</span>
        </p>
    }
}

/// The instant of the page clock, as the view stamps a creation.
fn js_now() -> Instant<Authored> {
    let ms = leptos::web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |p| p.time_origin() + p.now());
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the page clock counts whole milliseconds since 1970, far under the bound of a u64"
    )]
    let ms = ms as u64;
    Instant::<Authored>::new(ms)
}
