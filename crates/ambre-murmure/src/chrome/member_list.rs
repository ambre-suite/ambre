//! The panel that lists the members of the channel shown, and who can read it
//! (the Murmure members spec).

use super::MurmureRelay;
use crate::message::{LogicCommand, MemberView, MurmureCommand, Presence};
use crate::ui::channel_members_form_state::{Ask, Claim, Msg, Place, Readers, Shown, Tab};
use ambre_bus::{ChannelPlace, MemberInfo, MemberStanding, RestEvent, Role, UiEvent};
use ambre_chrome::{ChoiceRow, ChoiceView, Openness, PaletteKey, Show};
use ambre_core::id::{Channel, Id, User};
use ambre_core::index::Pos;
use ambre_core::{DisplayName, Validated};
use leptos::prelude::*;

/// The member list of the current channel (the Murmure members spec). A public
/// channel has two lists, who joined it and who is in its space
/// (`MURMURE-441`). Another channel has the first alone. A sentence over the
/// rows says who reads the channel (`MURMURE-976`). The filter runs on what
/// the page holds, and sends nothing (`MURMURE-454`). Choosing another member
/// goes through the relay, as in the palette (`MURMURE-455`), and `send`
/// carries what it answers.
#[component]
pub fn MemberList(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let state = relay.members_panel;
    let channel = Memo::new(move |_| relay.pane.get().shown_channel());
    Effect::new(move |_| {
        if let Some(channel) = channel.get() {
            let request = ambre_bus::next_request();
            if let Some(ask) = relay.tell_members_panel(Msg::Opened { channel, request }) {
                send.run(list_command(ask));
            }
        }
    });
    let public = Memo::new(move |_| matches!(relay.shown_place(), Some(ChannelPlace::Public(_))));
    let of_space = Memo::new(move |_| public.get() && state.with(|s| s.tab() == Tab::Space));
    let query = move || state.with(|s| s.query().to_owned());
    view! {
        <div class="murmure-members">
            <Show when=move || public.get()>
                {move || {
                    let name = relay.channel_name().get().map(Validated::into_string).unwrap_or_default();
                    let joined = relay.shown_rows().with(|rows| rows.as_ref().map_or(0, |r| Readers::of(r).signed.len()));
                    let all = relay.shown_members().with(Vec::len);
                    view! {
                        <ambre_chrome::SegmentBar
                            label=ambre_commands::tr!("Which members")
                            choices=vec![
                                ChoiceView::text(ambre_commands::trf!("In #{name} ({count})", name = name, count = joined)),
                                ChoiceView::text(ambre_commands::trf!("In the space ({count})", count = all)),
                            ]
                            selected=Signal::derive(move || Some(Pos::<ChoiceRow>::from_usize(match state.with(|s| s.tab()) {
                                Tab::Channel => 0,
                                Tab::Space => 1,
                            })))
                            on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                                let tab = if at.to_usize() == 0 { Tab::Channel } else { Tab::Space };
                                relay.tell_members_panel(Msg::TabPicked(tab));
                            })
                        />
                    }
                }}
            </Show>
            <input
                class="murmure-members-filter"
                type="search"
                aria-label=ambre_commands::tr!("Find a member")
                placeholder=ambre_commands::tr!("Find a member")
                prop:value=query
                on:input=move |ev| { relay.tell_members_panel(Msg::QueryTyped(event_target_value(&ev))); }
            />
            {move || if of_space.get() {
                space_rows(relay, send).into_any()
            } else {
                channel_rows(relay, send).into_any()
            }}
        </div>
    }
}

/// The members of the space of the channel shown, with who watches it.
fn space_rows(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let (rows, watchers) = (relay.shown_members(), relay.shown_watchers());
    view! {
        <ul aria-label=ambre_commands::tr!("Members of the space")>
            {move || {
                let (me, here) = (relay.me.get(), watchers.get());
                let query = relay.members_panel.with(|s| s.query().to_owned());
                rows.with(|members| {
                    crate::find_members(members, &query)
                        .into_iter()
                        .map(|member| member_view(MemberRow {
                            watching: Watching::of(here.contains(&member.user_id)),
                            choose: message_member(relay, send, me, member.user_id),
                            ..MemberRow::of(member.clone())
                        }))
                        .collect_view()
                })
            }}
        </ul>
    }
}

/// Who reads the channel shown, from the rows its signed log vouches for.
/// Any other row stands apart, under what is wrong with it (`MURMURE-975`).
fn channel_rows(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let rows = relay.shown_rows();
    let watchers = relay.shown_watchers();
    move || {
        let held = rows.get();
        match relay.members_panel.with(|s| s.shown(held.as_deref())) {
            Shown::Nothing => return ().into_any(),
            Shown::Failure => return failure(relay, send).into_any(),
            Shown::Rows => {}
        }
        let held = held.unwrap_or_default();
        let readers = Readers::of(&held);
        let shown = relay.shown_place();
        let place = match shown {
            Some(ChannelPlace::Private(_)) => Place::Private,
            Some(ChannelPlace::Direct) => Place::Direct,
            Some(ChannelPlace::Public(_)) | None => Place::Public,
        };
        let space = match shown {
            Some(ChannelPlace::Public(space) | ChannelPlace::Private(space)) => {
                relay.space_name(space)
            }
            Some(ChannelPlace::Direct) | None => String::new(),
        };
        let name = relay
            .channel_name()
            .get()
            .map(Validated::into_string)
            .unwrap_or_default();
        let claim = readers.claim(place);
        let warns = matches!(claim, Claim::Unproven(_) | Claim::SomeUnproven(_));
        let (first, then) = claim_words(claim, place, &name, &space);
        let (me, here) = (relay.me.get(), watchers.get());
        let words = relay
            .members_panel
            .with(|s| s.query().trim().to_lowercase());
        let found = |row: &&&MemberInfo| {
            words.is_empty() || row.display_name.as_str().to_lowercase().contains(&words)
        };
        let view_of = |row: &MemberInfo, signed: bool| {
            member_view(MemberRow {
                user: row.user_id,
                name: row.display_name.clone(),
                presence: relay.presence_of(row.user_id),
                watching: Watching::of(here.contains(&row.user_id)),
                role: (place != Place::Direct).then_some(row.role),
                standing: row.standing,
                choose: signed
                    .then(|| message_member(relay, send, me, row.user_id))
                    .flatten(),
            })
        };
        let unproven = readers
            .unproven
            .iter()
            .filter(found)
            .map(|row| view_of(row, false))
            .collect_view();
        let signed = readers
            .signed
            .iter()
            .filter(found)
            .map(|row| view_of(row, true))
            .collect_view();
        let apart = !readers.unproven.is_empty();
        view! {
            <p class="murmure-members-claim" data-tone=if warns { "warning" } else { "plain" } role=warns.then_some("alert")>
                <span
                    class=if warns { "murmure-i-alert" } else { "murmure-entry-icon" }
                    data-kind="private"
                    aria-hidden="true"
                ></span>
                <span><b>{first}</b>" "{then}</span>
            </p>
            {apart.then(|| view! {
                <ul class="murmure-members-unproven" aria-label=ambre_commands::tr!("Members no signed entry lets in")>{unproven}</ul>
            })}
            <ul class="murmure-members-signed" aria-label=ambre_commands::tr!("Members of the channel")>{signed}</ul>
            {(place != Place::Public).then(|| view! {
                <button
                    r#type="button"
                    class="murmure-members-invite"
                    on:click=move |_| relay.invite_open.set(Openness::Open)
                >
                    <span class="murmure-i-plus" aria-hidden="true"></span>
                    {ambre_commands::tr!("Invite someone")}
                </button>
            })}
        }
        .into_any()
    }
}

/// What the panel shows when the list did not load. It names nobody from an
/// older answer (`MURMURE-977`).
fn failure(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    view! {
        <div class="murmure-members-failed" role="alert">
            <b>{ambre_commands::tr!("The members did not load")}</b>
            <span>{ambre_commands::tr!("Nothing is shown from an older answer.")}</span>
            <button
                r#type="button"
                class="murmure-members-retry"
                on:click=move |_| {
                    let request = ambre_bus::next_request();
                    if let Some(ask) = relay.tell_members_panel(Msg::Retried { request }) {
                        send.run(list_command(ask));
                    }
                }
            >
                {ambre_commands::tr!("Retry")}
            </button>
        </div>
    }
}

/// The sentence of `claim`: its first words, then the rest.
fn claim_words(claim: Claim, place: Place, name: &str, space: &str) -> (String, String) {
    let nobody_proves = ambre_commands::tr!(
        "Nothing proves that they may read this channel. Ask its owner before you write anything sensitive."
    );
    match claim {
        Claim::Unproven(member) => (
            ambre_commands::trf!(
                "The server lists {name}, and no signed entry lets them in.",
                name = member.display_name.as_str()
            ),
            nobody_proves.to_owned(),
        ),
        Claim::SomeUnproven(count) => (
            ambre_commands::trf!(
                "The server lists {count} people that no signed entry lets in.",
                count = count.get()
            ),
            nobody_proves.to_owned(),
        ),
        Claim::EveryoneInSpace(count) => (
            ambre_commands::trf!(
                "Everyone in {space} can read #{name}.",
                space = space,
                name = name
            ),
            match count.get() {
                1 => ambre_commands::tr!("One person joined it.").to_owned(),
                count => ambre_commands::trf!("These {count} people joined it.", count = count),
            },
        ),
        Claim::OnlyYou => (
            ambre_commands::tr!("Only you hold the key of this channel.").to_owned(),
            String::new(),
        ),
        Claim::TwoOfYou => (
            ambre_commands::tr!("Only the two of you hold the key.").to_owned(),
            String::new(),
        ),
        Claim::OnlyThese(count) => (
            ambre_commands::trf!(
                "Only these {count} people hold the key of {name}.",
                count = count.get(),
                name = name
            ),
            if place == Place::Private {
                ambre_commands::trf!(
                    "Nobody else can read it, not even an owner of {space}.",
                    space = space
                )
            } else {
                String::new()
            },
        ),
    }
}

/// The word of a role.
fn role_word(role: Role) -> &'static str {
    match role {
        Role::Owner => ambre_commands::tr!("Owner"),
        Role::Editor => ambre_commands::tr!("Editor"),
        Role::Viewer | Role::Admin | Role::Member => ambre_commands::tr!("Viewer"),
    }
}

/// The mark of a row the signed log does not vouch for, and what it means
/// (`SYNC-108`). The words are the ones of the share dialog.
fn doubt_of(standing: MemberStanding) -> Option<(&'static str, &'static str)> {
    match standing {
        MemberStanding::Verified => None,
        MemberStanding::Unverified => Some((
            ambre_commands::tr!("Unverified"),
            ambre_commands::tr!("No signed entry links this member"),
        )),
        MemberStanding::Revoked => Some((
            ambre_commands::tr!("Revoked"),
            ambre_commands::tr!("A signed entry removed this member"),
        )),
    }
}

/// What a press on the row of `user` does: it writes to them. The user's own
/// row does nothing.
fn message_member(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    me: Option<Id<User>>,
    user: Id<User>,
) -> Option<(Callback<()>, &'static str)> {
    (Some(user) != me).then(|| {
        let choose = Callback::new(move |()| {
            if let Some(command) = relay.choose(PaletteKey::Member(user)) {
                send.run(command);
            }
        });
        (choose, ambre_commands::tr!("Message"))
    })
}

/// The command `ask` names.
fn list_command(ask: Ask) -> LogicCommand {
    let Ask::List { channel, request } = ask;
    LogicCommand::Channel {
        channel_id: channel,
        command: MurmureCommand::ListMembers { id: request },
    }
}

/// Whether a member watches the channel the pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Watching {
    Elsewhere,
    Here,
}

impl Watching {
    fn of(here: bool) -> Self {
        if here { Self::Here } else { Self::Elsewhere }
    }
}

/// One row of a list of members.
pub(super) struct MemberRow {
    pub user: Id<User>,
    pub name: Validated<DisplayName>,
    /// `None` when no open space tells it.
    pub presence: Option<Presence>,
    pub watching: Watching,
    /// `None` where nobody owns the channel.
    pub role: Option<Role>,
    /// What the signed log says of the row.
    pub standing: MemberStanding,
    /// What a press does, and its verb.
    pub choose: Option<(Callback<()>, &'static str)>,
}

impl MemberRow {
    /// The row of a member of a space.
    pub(super) fn of(member: MemberView) -> Self {
        Self {
            user: member.user_id,
            name: member.display_name,
            presence: Some(member.presence),
            watching: Watching::Elsewhere,
            role: None,
            standing: MemberStanding::Verified,
            choose: None,
        }
    }
}

/// One member: the avatar, the name, then the presence mark and the role. The
/// marks differ in shape as well as in colour, and each carries its word for a
/// screen reader (`MURMURE-443`, `MURMURE-520`). A row the user may act on is
/// a button, titled by the verb of what it does; the user's own row is not.
pub(super) fn member_view(row: MemberRow) -> impl IntoView {
    let mark = match (row.watching, row.presence) {
        (Watching::Here, _) => Some(("here", ambre_commands::tr!("In this channel"))),
        (_, Some(Presence::Online)) => Some(("online", ambre_commands::tr!("Online"))),
        (_, Some(Presence::Offline)) => Some(("offline", ambre_commands::tr!("Offline"))),
        (_, None) => None,
    };
    let doubt = doubt_of(row.standing);
    let color = ambre_draw::peer_rgb(&row.user);
    let name = row.name.as_str().to_owned();
    let who = view! {
        <ambre_chrome::Avatar name=row.name color=color user=Some(row.user) />
        <span class="murmure-member-who">
            <span class="murmure-member-name">{name.clone()}</span>
            {doubt.map(|(_, why)| view! { <small>{why}</small> })}
        </span>
        {doubt.map(|(chip, _)| view! { <span class="murmure-member-doubt">{chip}</span> })}
        {row.role.map(|role| view! { <span class="murmure-member-role">{role_word(role)}</span> })}
        {mark.map(|(state, word)| view! {
            <span class="murmure-presence" data-presence=state role="img" aria-label=word></span>
        })}
    };
    view! {
        <li class="murmure-member">
            {match row.choose {
                Some((choose, verb)) => {
                    view! {
                        <button
                            r#type="button"
                            class="murmure-member-open"
                            title=format!("{verb} {name}")
                            on:click=move |_| choose.run(())
                        >
                            {who}
                        </button>
                    }
                        .into_any()
                }
                None => who.into_any(),
            }}
        </li>
    }
}

impl MurmureRelay {
    /// Tell the panel what happened, and answer what it asks for.
    pub(super) fn tell_members_panel(&self, msg: Msg) -> Option<Ask> {
        self.members_panel.try_update(|s| s.update(msg)).flatten()
    }

    /// Take the listing the panel waits for, or its failure.
    pub(super) fn hear_listing<S>(&self, ev: &UiEvent<S, crate::message::Murmure>) {
        match ev {
            UiEvent::Rest {
                id: Some(id),
                evt: RestEvent::DocumentMembers { members, .. },
            } => {
                if let Some(channel) = self.members_panel.with_untracked(|s| s.awaits(*id)) {
                    self.members_listed(channel, members.clone());
                }
            }
            UiEvent::ApiError { id: Some(id), .. }
                if self
                    .members_panel
                    .with_untracked(|s| s.awaits(*id))
                    .is_some() =>
            {
                self.tell_members_panel(Msg::Failed(*id));
            }
            _ => {}
        }
    }

    /// Hold the members of `channel`, as listed now.
    pub(super) fn members_listed(&self, channel: Id<Channel>, members: Vec<MemberInfo>) {
        self.channel_members.update(|m| {
            m.insert(channel, members);
        });
        self.tell_members_panel(Msg::Listed(channel));
    }

    /// The members of the channel shown, `None` before their first listing.
    fn shown_rows(&self) -> Signal<Option<Vec<MemberInfo>>> {
        let (pane, rows) = (self.pane, self.channel_members);
        Signal::derive(move || {
            let channel = pane.get().shown_channel()?;
            rows.with(|m| m.get(&channel).cloned())
        })
    }

    /// Where the channel shown lies. One not joined yet lies in the space
    /// that lists it.
    pub(super) fn shown_place(&self) -> Option<ChannelPlace> {
        let channel = self.pane.get().shown_channel()?;
        self.sidebar.with(|s| {
            s.place_of(channel)
                .or_else(|| s.public_space_of(channel).map(ChannelPlace::Public))
        })
    }

    /// The presence of `user` in an open space, `None` when they are in none.
    fn presence_of(&self, user: Id<User>) -> Option<Presence> {
        self.members.with(|spaces| {
            spaces
                .values()
                .flatten()
                .find(|member| member.user_id == user)
                .map(|member| member.presence)
        })
    }
}
