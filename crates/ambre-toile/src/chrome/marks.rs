//! The emoji the user has on the selection, and the link of an element. The
//! bar, the panel and the quick sheet of a phone show them (`TOILE-UI-563`,
//! `TOILE-UI-567`).

use ambre_chrome::commands::{Reach, find};
use ambre_chrome::{ActionButton, ActionFlow, CountedTitleOf, Openness, Pressed, Show};
use ambre_core::id::{Element, Id};
use ambre_core::{Commands, StaticKey};
use leptos::html;
use leptos::prelude::*;

use super::icon_of;
use crate::message::LinkTarget;
use crate::ui::commands::COMMANDS;
use crate::ui::deck::DeckSignals;
use crate::ui::marks::Votable;
use crate::ui::menu::{REACTION_EMOJI, VOTE};
use crate::ui::menu_bar::{LINK_CLEAR, LINK_SET};
use crate::ui::panel::{self, PanelKind};
use crate::ui::style::StyleModel;

/// Whether the entry of `id` reads pressed on the selection.
pub(super) fn pressed(
    model: RwSignal<Option<StyleModel>>,
    id: StaticKey<Commands>,
) -> Signal<Pressed> {
    Signal::derive(move || {
        Pressed::from_bool(model.with(|m| m.as_ref().is_some_and(|m| m.marks.holds(id))))
    })
}

/// The four emoji side by side. The one the user has on every selected
/// element reads pressed, and a press on it takes it back.
pub(super) fn emoji(
    model: RwSignal<Option<StyleModel>>,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    let buttons = REACTION_EMOJI
        .iter()
        .filter_map(|(id, emoji)| {
            let (id, on) = (*id, pressed(model, *id));
            let name = ambre_commands::shown(&find(COMMANDS, id)?.title);
            Some(view! {
                <button
                    type="button"
                    class="toile-emoji"
                    data-reach=Reach::Command(id).marker()
                    aria-label=name
                    title=name
                    aria-pressed=move || on.get().aria()
                    on:mousedown=|ev| ev.prevent_default()
                    on:click=move |_| on_command.run(id)
                >
                    {emoji.as_str()}
                </button>
            })
        })
        .collect_view();
    view! {
        <div class="toile-emojis" role="group" aria-label=react_title()>{buttons}</div>
    }
    .into_any()
}

/// Whether the bar and the panel offer the vote, over one note
/// (`TOILE-UI-581`).
pub(super) fn takes_vote(model: RwSignal<Option<StyleModel>>) -> Memo<Votable> {
    Memo::new(move |_| model.with(|m| m.as_ref().map_or(Votable::No, |m| m.marks.votable)))
}

/// The emoji, then the vote for a note: the Reactions section of the panel, and
/// the head of the quick sheet.
pub(super) fn reactions(
    model: RwSignal<Option<StyleModel>>,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    let votes = takes_vote(model);
    let vote = move || {
        find(COMMANDS, VOTE)
            .filter(|_| votes.get() == Votable::Yes)
            .map(|command| {
                view! {
                    <ActionFlow>
                        <ambre_chrome::CommandButton
                            command=command
                            icon=icon_of(command)
                            labelled=ambre_chrome::Labelled::Text
                            pressed=Some(pressed(model, VOTE))
                            on_command=on_command
                        />
                    </ActionFlow>
                }
            })
    };
    view! {
        {emoji(model, on_command)}
        {vote}
    }
    .into_any()
}

/// The word the emoji show under.
fn react_title() -> &'static str {
    ambre_commands::shown(&panel::property(panel::REACT).title)
}

/// The React entry of the bar: a button that opens the four emoji.
pub(super) fn react_button(
    model: RwSignal<Option<StyleModel>>,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    let open = RwSignal::new(Openness::Closed);
    let root = NodeRef::<html::Span>::new();
    ambre_chrome::close_outside(open, root);
    let popover = NodeRef::<html::Div>::new();
    ambre_chrome::place_on_open(root, popover);
    let reacted = Signal::derive(move || {
        Pressed::from_bool(model.with(|m| m.as_ref().is_some_and(|m| m.marks.own.emoji.is_some())))
    });
    let choose = Callback::new(move |id| {
        on_command.run(id);
        open.set(Openness::Closed);
    });
    view! {
        <span class="ambre-color" node_ref=root data-reach=Reach::Property(panel::REACT).marker()>
            <ambre_chrome::IconButton
                icon=icondata::LuSmile
                label=react_title()
                pressed=Some(reacted)
                expanded=Some(open.into())
                size=ambre_chrome::ControlSize::Large
                look=ambre_chrome::IconLook::Ghost
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            />
            <Show when=move || open.get() == Openness::Open fallback=|| ()>
                <div class="ambre-color-popover toile-emoji-popover" node_ref=popover>{emoji(model, choose)}</div>
            </Show>
        </span>
    }
    .into_any()
}

/// The emoji and the vote at the head of the quick sheet of a phone. A
/// selection of arrows and a text under edit show none.
pub fn quick_reactions(
    model: RwSignal<Option<StyleModel>>,
    on_command: Callback<StaticKey<Commands>>,
) -> ViewFn {
    let reacts = Memo::new(move |_| {
        model.with(|m| {
            PanelKind::of(m.as_ref())
                .bar()
                .contains(&Reach::Property(panel::REACT))
        })
    });
    // The inner closure follows the selection while the sheet stays open.
    ViewFn::from(move || move || reacts.get().then(|| reactions(model, on_command)))
}

/// Where the link of the element leads, in words.
fn link_words(link: &LinkTarget, deck: DeckSignals) -> String {
    match link {
        LinkTarget::Url(url) => url.as_str().to_owned(),
        LinkTarget::Frame(id) => deck
            .view
            .with(|deck| {
                let named = |f: &&crate::message::DeckFrame| {
                    Id::<Element>::from(f.id.clone()) == *id && !f.name.is_empty()
                };
                let mut frames = deck.slides.iter().chain(&deck.off_deck);
                frames.find(named).map(|f| f.name.clone())
            })
            .unwrap_or_else(|| ambre_commands::tr!("A frame on this board").to_owned()),
        LinkTarget::Document { .. } => ambre_commands::tr!("Another document").to_owned(),
    }
}

/// The Link section of the panel: where the link leads, then the command that
/// sets it and the one that removes it. A locked element shows its link alone
/// (`TOILE-UI-564`).
pub(super) fn link_section(
    model: RwSignal<Option<StyleModel>>,
    deck: DeckSignals,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    let link = Memo::new(move |_| model.with(|m| m.as_ref().and_then(|m| m.marks.link.clone())));
    let opens = Memo::new(move |_| model.with(|m| PanelKind::opens(m.as_ref())));
    let title = CountedTitleOf::new(move |id| {
        (id == LINK_SET && link.with(Option::is_some)).then(super::menu::link_title)
    });
    let button = move |id: StaticKey<Commands>, label| {
        find(COMMANDS, id).map(|command| {
            view! {
                <ActionButton
                    command=command
                    icon_of=icon_of
                    on_command=on_command
                    label=label
                    counted=Some(title)
                />
            }
        })
    };
    let actions = move || {
        opens.get().then(|| {
            let held = link.with(Option::is_some);
            let label = held.then_some(ambre_commands::words!("Edit link..."));
            view! {
                <ActionFlow>
                    {button(LINK_SET, label)}
                    {held.then(|| button(LINK_CLEAR, None)).flatten()}
                </ActionFlow>
            }
        })
    };
    view! {
        {move || link.get().map(|link| view! {
            <p class="toile-link-target">{link_words(&link, deck)}</p>
        })}
        {actions}
    }
    .into_any()
}
