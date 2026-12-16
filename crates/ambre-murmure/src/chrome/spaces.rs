// ambre-murmure/src/chrome/spaces.rs
// ============================================================================
// The top of the Murmure sidebar: the space switcher and its list of spaces.
// The screen that creates or joins a space, and the controls of the space.
// The Murmure layout spec draws the look of the sidebar. The Murmure spaces
// spec states the screen.
// ============================================================================

use ambre_bus::{SpaceColour, SpaceMark};
use ambre_chrome::Show;
use ambre_core::index::Pos;
use ambre_core::{Authored, Instant, StaticKey};
use leptos::prelude::*;

use super::MurmureRelay;
use super::prompts::{
    INVITE_TO_SPACE, NEW_CHANNEL, PromptControl, PromptForm, SECTION_NEW_CHANNEL, SWITCHER_INVITE,
    UNNAMED_SPACE,
};
use crate::message::LogicCommand;
use crate::ui::commands::SHOW_SPACE;
use crate::ui::space_screen::{
    JoinOutcome, JoinRefusal, LinkReading, PendingJoin, SpaceDraft, held_in, join_fragment,
    shown_pin,
};
use crate::{ShownMark, SpaceActivity, SpaceHead, SpaceRanks};
use ambre_core::{Css, Px, Validated};

/// The mark of a space: its initials on its colour, a question mark for a space whose name
/// gives none (`MURMURE-754`).
fn mark_view(mark: ShownMark) -> impl IntoView {
    let initials = mark
        .initials
        .map_or_else(|| "?".to_owned(), Validated::into_string);
    view! {
        <span class="murmure-space-mark" data-colour=mark.colour.word() aria-hidden="true">
            {initials}
        </span>
    }
}

/// Where the list of spaces hangs: under the switcher, as wide as it, in the coordinates of
/// the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct MenuPlace {
    top: Px<Css>,
    left: Px<Css>,
    width: Px<Css>,
}

/// The name a head shows: its own, or the words of a space with none.
pub fn head_name(head: &SpaceHead) -> String {
    head.name.as_ref().map_or_else(
        || ambre_commands::shown(&UNNAMED_SPACE).to_owned(),
        |name| name.as_str().to_owned(),
    )
}

/// The top of the sidebar (the Murmure spaces spec, the Murmure layout spec). The switcher names the space shown with its mark (`MURMURE-711`,
/// `MURMURE-754`). Its list shows each space with its mark, a tick, a dot and a chord
/// (`MURMURE-755`); a choice shows that space and opens nothing (`MURMURE-712`). Its last row
/// opens the screen (`MURMURE-756`). `now` stamps a creation, and `send` carries what the relay
/// answers.
#[component]
pub fn SpaceList(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    now: Callback<(), Instant<Authored>>,
) -> impl IntoView {
    relay.take_pending_join();
    // A phone list sets the search on the row of the switcher, and shows no command bar over
    // it (`MURMURE-875`). The stylesheet shows this control under the phone width alone.
    let search_open = Signal::derive(move || relay.search.with(|s| s.open));
    let search_tip = crate::ui::commands::COMMANDS
        .iter()
        .find(|c| c.id == crate::ui::commands::SEARCH)
        .map(|command| Signal::stored(ambre_chrome::CommandTip::of(command)));
    let heads = relay.space_heads();
    let shown = relay.shown_space();
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let button_ref = NodeRef::<leptos::html::Button>::new();
    // The sidebar scrolls, so it would clip a list hung inside it. The list is fixed to the
    // window instead, under the place the switcher reads as it opens.
    let place = RwSignal::new(MenuPlace::default());
    let menu_ref = NodeRef::<leptos::html::Div>::new();
    // An opened list takes the focus, so the keys reach it (`CHROME-026`).
    Effect::new(move |_| {
        if let Some(menu) = menu_ref.get() {
            ambre_chrome::focus_first_item(&menu);
        }
    });
    let close = move || open.set(ambre_chrome::Openness::Closed);
    let head_shown = Memo::new(move |_| {
        let shown = shown.get();
        heads.get().into_iter().find(|h| Some(h.space) == shown)
    });
    // `Invite people` of the menu opens its form under the switcher, for the owner of the space
    // shown (`MURMURE-848`).
    let inviting = RwSignal::new(ambre_chrome::Openness::Closed);
    let owns = move || head_shown.with(|h| h.as_ref().is_some_and(SpaceHead::is_owner));
    let invite = Callback::new(move |email: String| {
        let space = head_shown.with_untracked(|h| h.as_ref().map(|h| h.space))?;
        relay.invite_to_space(space, email)
    });
    let button = move || {
        let (mark, name) = head_shown.get().map_or_else(
            || {
                (
                    None,
                    ambre_commands::tr!("No space yet", "Aucun espace pour l'instant").to_owned(),
                )
            },
            |head| (Some(head.shown_mark()), head_name(&head)),
        );
        view! {
            {mark.map(mark_view)}
            <span class="murmure-space-button-name">{name}</span>
            <span class="murmure-i-chevron" aria-hidden="true"></span>
        }
    };
    let rows = move || {
        let shown = shown.get();
        heads
            .get()
            .into_iter()
            .enumerate()
            .map(|(rank, head)| {
                let chord = SHOW_SPACE
                    .get(rank)
                    .and_then(|id| crate::ui::commands::chord_of(*id));
                let picked = Some(head.space) == shown;
                let mark = head.shown_mark();
                let name = head_name(&head);
                let pick = move |_| {
                    relay.show_space(Pos::<SpaceRanks>::from_usize(rank));
                };
                view! {
                    <button
                        r#type="button"
                        role="menuitemradio"
                        class="murmure-space-row"
                        aria-checked=if picked { "true" } else { "false" }
                        on:click=pick
                    >
                        {mark_view(mark)}
                        <span class="murmure-space-row-name">{name}</span>
                        {picked.then(|| view! { <span class="murmure-space-tick" aria-hidden="true"></span> })}
                        {(head.activity == SpaceActivity::Active && !picked).then(|| view! {
                            <span class="murmure-space-dot" role="img" aria-label=ambre_commands::tr!("New messages", "Nouveaux messages")></span>
                        })}
                        {chord.map(|binding| view! { <ambre_chrome::Kbd binding=binding /> })}
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <section class="murmure-spaces" aria-label=ambre_commands::tr!("Spaces", "Espaces")>
            <div class="murmure-space-switch">
                <button
                    r#type="button"
                    class="murmure-space-button"
                    aria-label=ambre_commands::tr!("Switch space", "Changer d'espace")
                    aria-haspopup="menu"
                    aria-expanded=move || open.get().aria()
                    node_ref=button_ref
                    on:click=move |_| {
                        if let Some(el) = button_ref.get_untracked() {
                            let r = el.get_bounding_client_rect();
                            place.set(MenuPlace {
                                top: Px::<Css>::new(r.bottom() as f32),
                                left: Px::<Css>::new(r.left() as f32),
                                width: Px::<Css>::new(r.width() as f32),
                            });
                        }
                        open.update(|o| *o = o.toggled());
                    }
                >
                    {button}
                </button>
                {search_tip.map(|tip| view! {
                    <ambre_chrome::IconButton
                        icon=icondata::LuSearch
                        tip=tip
                        look=ambre_chrome::IconLook::Ghost
                        size=ambre_chrome::ControlSize::Large
                        class="murmure-space-search"
                        expanded=Some(search_open)
                        on_press=Callback::new(move |()| relay.toggle_search())
                    />
                })}
                <Show when=move || open.get() == ambre_chrome::Openness::Open>
                    <div class="murmure-space-backdrop" on:pointerdown=move |_| close()></div>
                    <div
                        class="murmure-space-menu"
                        style:--menu-top=move || format!("{}px", place.get().top.get())
                        style:--menu-left=move || format!("{}px", place.get().left.get())
                        style:--menu-width=move || format!("{}px", place.get().width.get())
                        role="menu"
                        aria-label=ambre_commands::tr!("Spaces", "Espaces")
                        node_ref=menu_ref
                        on:click=move |_| close()
                        on:keydown=move |ev| {
                            if let Some(menu) = menu_ref.get_untracked() {
                                ambre_chrome::on_menu_keydown(&ev, &menu, close);
                            }
                        }
                    >
                        <span class="murmure-space-grab" aria-hidden="true"></span>
                        <h4 class="murmure-space-menu-title">{ambre_commands::tr!("Spaces", "Espaces")}</h4>
                        {rows}
                        <hr />
                        <Show when=owns>
                            <button
                                r#type="button"
                                role="menuitem"
                                class="murmure-space-invite-item"
                                aria-haspopup="dialog"
                                on:click=move |_| inviting.set(ambre_chrome::Openness::Open)
                            >
                                <span class="murmure-i-users" aria-hidden="true"></span>
                                {ambre_commands::shown(&INVITE_TO_SPACE.toggle)}
                            </button>
                        </Show>
                        <button
                            r#type="button"
                            role="menuitem"
                            class="murmure-new-space-toggle"
                            aria-haspopup="dialog"
                            on:click=move |_| relay.open_space_screen()
                        >
                            <span class="murmure-i-plus" aria-hidden="true"></span>
                            {ambre_commands::tr!("Create or join a space", "Cr\u{e9}er ou rejoindre un espace")}
                        </button>
                    </div>
                </Show>
                <PromptForm words=SWITCHER_INVITE send=send on_submit=invite open=inviting />
            </div>
            <super::Shortcuts relay=relay />
            <EmptySpace relay=relay send=send now=now head=head_shown />
        </section>
    }
}

/// The two controls of `head`, as its role allows.
fn controls(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    now: Callback<(), Instant<Authored>>,
    head: &SpaceHead,
) -> impl IntoView + use<> {
    let space = head.space;
    let new_channel = head.is_admin().then(|| {
        let on_submit =
            Callback::new(move |name: String| relay.create_channel(space, name, now.run(())));
        view! { <PromptControl words=NEW_CHANNEL send=send on_submit=on_submit /> }
    });
    let invite = head.is_owner().then(|| {
        let on_submit = Callback::new(move |email: String| relay.invite_to_space(space, email));
        view! { <PromptControl words=INVITE_TO_SPACE send=send on_submit=on_submit /> }
    });
    view! { {new_channel} {invite} }
}

/// The box of a space with no channel: it says so, and holds the two controls
/// (`MURMURE-773`).
#[component]
fn EmptySpace(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    now: Callback<(), Instant<Authored>>,
    head: Memo<Option<SpaceHead>>,
) -> impl IntoView {
    let empty = relay.shown_space_is_empty();
    move || {
        let head = head.get()?;
        (empty.get() && head.role.is_some()).then(|| {
            let alone = if head.is_owner() {
                ambre_commands::tr!(
                    "No channel yet. Only you are in this space.",
                    "Aucun canal pour l'instant. Vous \u{ea}tes la seule personne de cet espace."
                )
            } else {
                ambre_commands::tr!("No channel yet.", "Aucun canal pour l'instant.")
            };
            // The head holds the `+` of a category head, for the owner and the editors
            // (`MURMURE-870`).
            let space = head.space;
            let adding = RwSignal::new(ambre_chrome::Openness::Closed);
            let add = head.is_admin().then(|| {
                let label = ambre_commands::shown(&NEW_CHANNEL.toggle);
                view! {
                    <button
                        r#type="button"
                        class="murmure-section-add"
                        aria-label=label
                        title=label
                        aria-expanded=move || adding.get().aria()
                        on:click=move |_| adding.update(|o| *o = o.toggled())
                    >
                        <span class="murmure-i-plus" aria-hidden="true"></span>
                    </button>
                }
            });
            let form = head.is_admin().then(|| {
                let on_submit =
                    Callback::new(move |name: String| relay.create_channel(space, name, now.run(())));
                view! { <PromptForm words=SECTION_NEW_CHANNEL send=send on_submit=on_submit open=adding /> }
            });
            view! {
                <h3 class="murmure-empty-space-head">
                    {ambre_commands::tr!("Channels", "Canaux")}
                    {add}
                </h3>
                {form}
                <div class="murmure-space murmure-empty-space">
                    <p>{alone}</p>
                    {controls(relay, send, now, &head)}
                </div>
            }
        })
    }
}

/// The card of a space that waits for its first channel, in place of the channel
/// (`MURMURE-823`). It shows the mark, `<name> is ready` and a line that the user owns it
/// alone. It holds the two controls of the space (`MURMURE-825`), and sends nothing by itself
/// (`MURMURE-828`). The shell lays it over the canvas of the channel.
#[component]
pub fn SpaceReady(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    now: Callback<(), Instant<Authored>>,
) -> impl IntoView {
    let ready = relay.ready_space();
    move || {
        ready.get().map(|head| {
            let name = head_name(&head);
            view! {
                <section class="murmure-ready" aria-label=name.clone()>
                    <div class="murmure-ready-card">
                        {mark_view(head.shown_mark())}
                        <h2>{ambre_commands::trf!("{name} is ready", "{name} est pr\u{ea}t")}</h2>
                        <p>{ambre_commands::tr!(
                            "You are its owner, and its only member. Add a first channel, then invite the people who belong here.",
                            "Vous en \u{ea}tes propri\u{e9}taire, et seul membre. Ajoutez un premier canal, puis invitez les personnes qui y ont leur place."
                        )}</p>
                        <div class="murmure-space murmure-ready-acts">{controls(relay, send, now, &head)}</div>
                    </div>
                </section>
            }
        })
    }
}

/// The screen that creates or joins a space: a dialog on a desktop, the whole view on a phone
/// (`MURMURE-764`, `MURMURE-774`). Create stores the name and the mark, and shows the new space
/// (`MURMURE-767`). Join reloads the page on the pin of the link (`MURMURE-771`).
///
/// The shell mounts it outside the sidebar. A phone hides the sidebar while it shows a
/// channel, and a dialog inside a hidden region would not show.
#[component]
pub fn SpaceScreen(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    now: Callback<(), Instant<Authored>>,
) -> impl IntoView {
    let open = relay.space_screen;
    let draft = relay.space_draft;
    let close = move |_| open.set(ambre_chrome::Openness::Closed);
    let create = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some((name, mark)) = draft.with_untracked(SpaceDraft::creation) else {
            return;
        };
        let command = relay.create_marked_space(name, mark, now.run(()));
        send.run(command);
        draft.set(SpaceDraft::default());
        open.set(ambre_chrome::Openness::Closed);
    };
    let join = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        match draft.with_untracked(SpaceDraft::reading) {
            LinkReading::Whole(pin) => relay.follow_join(&pin),
            LinkReading::Cut | LinkReading::NoPin => {
                draft.update(|d| d.refusal = Some(JoinRefusal::Cut));
            }
        }
    };
    let shown_initials = move || draft.with(|d| d.shown_initials().map(|i| i.as_str().to_owned()));
    let initials_field = move || {
        draft.with(|d| {
            d.initials.clone().unwrap_or_else(|| {
                d.shown_initials()
                    .map(|i| i.as_str().to_owned())
                    .unwrap_or_default()
            })
        })
    };
    let blank = move || draft.with(|d| d.typed_name().is_none());
    let palette = move || {
        SpaceColour::ALL
        .into_iter()
        .map(|colour| {
            view! {
                <button
                    r#type="button"
                    class="murmure-space-swatch"
                    data-colour=colour.word()
                    aria-label=colour_label(colour)
                    aria-pressed=move || if draft.with(|d| d.colour == colour) { "true" } else { "false" }
                    on:click=move |_| draft.update(|d| d.colour = colour)
                ></button>
            }
        })
        .collect_view()
    };
    let screen_class = StaticKey::<ambre_core::CssClasses>::new("murmure-space-screen");
    let message = move || {
        let (refusal, reading) = draft.with(|d| (d.refusal, d.reading()));
        match (refusal, reading) {
            (Some(JoinRefusal::Cut), _) => view! {
                <p class="murmure-join-note" data-tone="refused" role="alert">
                    <span class="murmure-i-alert" aria-hidden="true"></span>
                    <span>
                        <b>{ambre_commands::tr!("This link is cut short.", "Ce lien est coup\u{e9}.")}</b>
                        " "
                        {ambre_commands::tr!(
                            "The mark of the key of the person who invited you is missing at the end. Copy the whole link again from their message.",
                            "La marque de la cl\u{e9} de la personne qui vous a invit\u{e9} manque \u{e0} la fin. Copiez de nouveau le lien entier depuis son message."
                        )}
                    </span>
                </p>
            }
            .into_any(),
            (Some(JoinRefusal::NoLongerOpens), _) => view! {
                <p class="murmure-join-note" data-tone="refused" role="alert">
                    <span class="murmure-i-alert" aria-hidden="true"></span>
                    <span>
                        <b>{ambre_commands::tr!("This invite no longer opens a space.", "Cette invitation n'ouvre plus d'espace.")}</b>
                        " "
                        {ambre_commands::tr!(
                            "The owner withdrew it, or sent it to another address than the one you signed in with. Ask the owner to invite you again.",
                            "Le propri\u{e9}taire l'a retir\u{e9}e, ou l'a envoy\u{e9}e \u{e0} une autre adresse que celle de votre connexion. Demandez-lui de vous inviter de nouveau."
                        )}
                    </span>
                </p>
            }
            .into_any(),
            (None, LinkReading::Whole(pin)) => view! {
                <p class="murmure-join-note" data-tone="pinned">
                    <span class="murmure-i-shield" aria-hidden="true"></span>
                    <span>
                        {ambre_commands::tr!("Invited by the key", "Invit\u{e9} par la cl\u{e9}")}
                        " "
                        <span class="murmure-pin">{shown_pin(&pin)}</span>
                        {ambre_commands::tr!(
                            ". Murmure checks the space against it when it opens.",
                            ". Murmure v\u{e9}rifie l'espace avec elle \u{e0} son ouverture."
                        )}
                    </span>
                </p>
            }
            .into_any(),
            (None, LinkReading::Cut | LinkReading::NoPin) => view! {
                <p class="murmure-join-note">
                    <span class="murmure-i-link" aria-hidden="true"></span>
                    <span>{ambre_commands::tr!(
                        "The owner of a space invites your address, then sends you the link.",
                        "Le propri\u{e9}taire d'un espace invite votre adresse, puis vous envoie le lien."
                    )}</span>
                </p>
            }
            .into_any(),
        }
    };
    let refused = move || draft.with(|d| d.refusal.is_some());
    view! {
        <ambre_chrome::Dialog
            open=open
            class=screen_class
        >
            <div class="murmure-sj-head">
                <button r#type="button" class="murmure-sj-back" aria-label=ambre_commands::tr!("Back", "Retour") on:click=close>
                    <span class="murmure-i-back" aria-hidden="true"></span>
                </button>
                // The modal gives the focus to the title as it opens, so no control
                // draws a ring before the user acts (`MURMURE-842`).
                <h3 class="murmure-sj-title" tabindex="-1" autofocus=true>{ambre_commands::tr!("Create or join a space", "Cr\u{e9}er ou rejoindre un espace")}</h3>
                <kbd class="murmure-sj-esc">"Esc"</kbd>
                <button r#type="button" class="murmure-sj-close" aria-label=ambre_commands::tr!("Close", "Fermer") on:click=close>
                    <span class="murmure-i-cross" aria-hidden="true"></span>
                </button>
            </div>
            <form class="murmure-sj-section murmure-new-space" on:submit=create>
                <h4 class="murmure-sj-label">{ambre_commands::tr!("Create a space", "Cr\u{e9}er un espace")}</h4>
                <div class="murmure-sj-create">
                    <span
                        class="murmure-space-mark murmure-sj-mark"
                        data-colour=move || draft.with(|d| d.colour.word())
                        data-blank=move || if shown_initials().is_none() { "true" } else { "false" }
                        aria-hidden="true"
                    >
                        {move || shown_initials().unwrap_or_else(|| "?".to_owned())}
                    </span>
                    <div class="murmure-sj-fields">
                        <div class="murmure-sj-line">
                            <label class="murmure-field murmure-sj-name">
                                <span>{ambre_commands::tr!("Name", "Nom")}</span>
                                <input
                                    class="murmure-new-space-field"
                                    r#type="text"
                                    maxlength="40"
                                    autocomplete="off"
                                    placeholder=ambre_commands::tr!("A team or a project", "Une \u{e9}quipe ou un projet")
                                    prop:value=move || draft.with(|d| d.name.clone())
                                    on:input=move |ev| draft.update(|d| d.name = event_target_value(&ev))
                                />
                            </label>
                            <label class="murmure-field murmure-sj-initials">
                                <span>{ambre_commands::tr!("Initials", "Initiales")}</span>
                                <input
                                    class="murmure-new-space-initials"
                                    r#type="text"
                                    maxlength="2"
                                    autocomplete="off"
                                    prop:value=initials_field
                                    on:input=move |ev| {
                                        let typed = event_target_value(&ev);
                                        draft.update(|d| {
                                            d.initials = (!typed.trim().is_empty()).then_some(typed);
                                        });
                                    }
                                />
                            </label>
                        </div>
                        <div class="murmure-field">
                            <span>{ambre_commands::tr!("Colour", "Couleur")}</span>
                            <div class="murmure-space-palette">{palette}</div>
                        </div>
                    </div>
                </div>
                <div class="murmure-sj-foot">
                    <span class="murmure-sj-hint">{ambre_commands::tr!(
                        "You become its owner. No one else joins until you invite them.",
                        "Vous en devenez propri\u{e9}taire. Personne d'autre n'y entre avant votre invitation."
                    )}</span>
                    <button r#type="submit" class="murmure-sj-primary" prop:disabled=blank>
                        <span class="murmure-sj-wide">{ambre_commands::tr!("Create the space", "Cr\u{e9}er l'espace")}</span>
                        <span class="murmure-sj-narrow">{ambre_commands::tr!("Create", "Cr\u{e9}er")}</span>
                    </button>
                </div>
            </form>
            <div class="murmure-sj-or">{ambre_commands::tr!("or", "ou")}</div>
            <form class="murmure-sj-section murmure-join-space" on:submit=join>
                <h4 class="murmure-sj-label">{ambre_commands::tr!("Join a space", "Rejoindre un espace")}</h4>
                <label class="murmure-field murmure-sj-link" data-refused=move || if refused() { "true" } else { "false" }>
                    <span>{ambre_commands::tr!("Invite link", "Lien d'invitation")}</span>
                    <input
                        class="murmure-join-space-field"
                        r#type="text"
                        autocomplete="off"
                        spellcheck="false"
                        placeholder=ambre_commands::tr!("Paste the link the owner sent you", "Collez le lien que le propri\u{e9}taire vous a envoy\u{e9}")
                        prop:value=move || draft.with(|d| d.link.clone())
                        on:input=move |ev| draft.update(|d| d.set_link(event_target_value(&ev)))
                    />
                </label>
                <button
                    r#type="submit"
                    class="murmure-sj-join"
                    prop:disabled=move || !draft.with(SpaceDraft::can_join)
                >
                    {ambre_commands::tr!("Join", "Rejoindre")}
                </button>
                {message}
            </form>
        </ambre_chrome::Dialog>
    }
}

/// The accessible name of a swatch of the palette.
fn colour_label(colour: SpaceColour) -> &'static str {
    match colour {
        SpaceColour::Amber => ambre_commands::tr!("Amber", "Ambre"),
        SpaceColour::Brick => ambre_commands::tr!("Brick", "Brique"),
        SpaceColour::Rose => ambre_commands::tr!("Rose", "Rose"),
        SpaceColour::Violet => ambre_commands::tr!("Violet", "Violet"),
        SpaceColour::Blue => ambre_commands::tr!("Blue", "Bleu"),
        SpaceColour::Ocean => ambre_commands::tr!("Ocean", "Oc\u{e9}an"),
        SpaceColour::Teal => ambre_commands::tr!("Teal", "Sarcelle"),
        SpaceColour::Green => ambre_commands::tr!("Green", "Vert"),
        SpaceColour::Ochre => ambre_commands::tr!("Ochre", "Ocre"),
        SpaceColour::Slate => ambre_commands::tr!("Slate", "Ardoise"),
    }
}

impl MurmureRelay {
    /// Opens the screen that creates or joins a space, empty (`MURMURE-756`).
    pub fn open_space_screen(&self) {
        self.space_draft.set(SpaceDraft::default());
        self.space_screen.set(ambre_chrome::Openness::Open);
    }

    /// Whether the space the sidebar shows holds no channel: none joined, none to join
    /// (`MURMURE-773`).
    pub fn shown_space_is_empty(&self) -> Memo<bool> {
        let (sidebar, shown) = (self.sidebar, self.shown_space());
        Memo::new(move |_| {
            let Some(space) = shown.get() else {
                return false;
            };
            sidebar.with(|s| {
                !s.sections_in(Some(space)).iter().any(|section| {
                    section.group != crate::SidebarGroup::Direct && !section.entries.is_empty()
                })
            })
        })
    }

    /// The head of the space shown while it waits for its first channel: no channel, and the
    /// user owns it. The content region then shows its ready card (`MURMURE-823`).
    pub fn ready_space(&self) -> Memo<Option<SpaceHead>> {
        let (heads, shown, empty) = (
            self.space_heads(),
            self.shown_space(),
            self.shown_space_is_empty(),
        );
        Memo::new(move |_| {
            let shown = shown.get();
            heads
                .get()
                .into_iter()
                .find(|h| Some(h.space) == shown)
                .filter(|h| empty.get() && h.is_owner())
        })
    }

    /// Create a space named `name` and marked `mark`, with the user as its owner, and show it
    /// once the sidebar lists it (`MURMURE-767`).
    pub fn create_marked_space(
        &self,
        name: ambre_core::Validated<ambre_core::Name>,
        mark: SpaceMark,
        now: Instant<Authored>,
    ) -> LogicCommand {
        let space_id = ambre_core::id::Id::<ambre_core::id::Space>::mint();
        self.space.set(Some(space_id));
        LogicCommand::CreateSpace {
            space_id,
            name,
            mark,
            now,
        }
    }

    /// Follows a join: the page reloads on the pin of the link, and on the spaces it holds. Its
    /// boot then reads the pin as a followed link does (`MURMURE-771`, `SYNC-236`). The
    /// address keeps the path of the page, so a pasted link never leads the page elsewhere.
    pub fn follow_join(&self, pin: &ambre_core::FixedBytes<ambre_core::InviterPin>) {
        let held = self.sidebar.with_untracked(crate::Sidebar::opened_spaces);
        let Some(window) = leptos::web_sys::window() else {
            return;
        };
        let location = window.location();
        let _ = location.set_hash(&join_fragment(pin, &PendingJoin::new(held)));
        let _ = location.reload();
    }

    /// The join the address of the page carries, taken once at the mount of the sidebar
    /// (`MURMURE-772`).
    pub fn take_pending_join(&self) {
        let joined = leptos::web_sys::window()
            .and_then(|w| w.location().hash().ok())
            .and_then(|fragment| held_in(&fragment));
        if joined.is_some() {
            self.pending_join.set(joined);
        }
    }

    /// What a pending join learnt: a new space shows, or the screen says the invite no longer
    /// opens one (`MURMURE-772`).
    pub(super) fn settle_join(&self, step: impl FnOnce(&mut PendingJoin) -> JoinOutcome) {
        let outcome = self
            .pending_join
            .try_update(|pending| pending.as_mut().map(step))
            .flatten();
        match outcome {
            Some(JoinOutcome::Opened(space)) => {
                self.pending_join.set(None);
                forget_held();
                self.space.set(Some(space));
            }
            Some(JoinOutcome::NoLongerOpens) => {
                self.pending_join.set(None);
                forget_held();
                let link = leptos::web_sys::window()
                    .and_then(|w| w.location().href().ok())
                    .unwrap_or_default();
                self.space_draft.set(SpaceDraft {
                    link,
                    refusal: Some(JoinRefusal::NoLongerOpens),
                    ..SpaceDraft::default()
                });
                self.space_screen.set(ambre_chrome::Openness::Open);
            }
            Some(JoinOutcome::Waiting) | None => {}
        }
    }
}

/// Takes the held spaces out of the address once the join settled, so a reload checks
/// nothing again. The pin stays, as a followed link leaves it.
fn forget_held() {
    let Some(window) = leptos::web_sys::window() else {
        return;
    };
    let location = window.location();
    let (Ok(path), Ok(fragment)) = (location.pathname(), location.hash()) else {
        return;
    };
    let pin = fragment.split('&').next().unwrap_or_default().to_owned();
    if let Ok(history) = window.history() {
        let _ = history.replace_state_with_url(
            &leptos::wasm_bindgen::JsValue::NULL,
            "",
            Some(&format!("{path}{pin}")),
        );
    }
}
