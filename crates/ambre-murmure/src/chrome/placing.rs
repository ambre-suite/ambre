//! The dialog that gives a channel its topic and its category, and the words that
//! say where the channel went (the Murmure channels spec).

use super::MurmureRelay;
use crate::message::{LogicCommand, MurmureCommand, SpaceCommand};
use crate::ui::placing_form_state::{Ask, Msg, Pick, State, Target};
use ambre_bus::{ChannelPlace, UiEvent};
use ambre_chrome::{ChoiceRow, ChoiceView, Openness, Show, Toasts};
use ambre_core::id::{Category, Channel, Id};
use ambre_core::index::Pos;
use ambre_core::{Flag as _, StaticKey, Visibility};
use leptos::prelude::*;

impl MurmureRelay {
    /// Open the dialog of `channel`. A private channel opens first: its `meta`
    /// holds both. Nothing opens before they are read, or a save would clear
    /// what the user never saw.
    pub(super) fn ask_placing(&self, channel: Id<Channel>) -> Option<LogicCommand> {
        let place = self.sidebar.with_untracked(|s| s.place_of(channel))?;
        let visibility = match place {
            ChannelPlace::Public(_) => Visibility::Public,
            ChannelPlace::Private(_) => Visibility::Private,
            ChannelPlace::Direct => return None,
        };
        let space = place.space()?;
        let (placing, held) = self
            .sidebar
            .with_untracked(|s| Some((s.placing_of(channel)?, s.categories_of(space))))?;
        self.placing.update(|s| {
            s.update(Msg::Opened {
                target: Target {
                    channel,
                    space,
                    visibility,
                },
                placing,
                held,
            });
        });
        match visibility {
            Visibility::Public => None,
            Visibility::Private => self.select(channel),
        }
    }

    /// The commands `ask` names, the new category first. It keeps the category
    /// the channel goes to, so the page says when it is there.
    fn place(&self, ask: Ask) -> Vec<LogicCommand> {
        let Ask::Place {
            target,
            placing,
            new,
        } = ask;
        let before = self
            .sidebar
            .with_untracked(|s| s.placing_of(target.channel))
            .and_then(|placing| placing.category);
        self.moving.set(
            placing
                .category
                .filter(|to| Some(*to) != before)
                .map(|to| (target.channel, to)),
        );
        let mut commands: Vec<LogicCommand> = new
            .map(|(category_id, name)| LogicCommand::Space {
                space_id: target.space,
                command: SpaceCommand::AddCategory {
                    category_id,
                    name,
                    position: self
                        .sidebar
                        .with_untracked(|s| s.next_category(target.space)),
                },
            })
            .into_iter()
            .collect();
        commands.push(match target.visibility {
            Visibility::Public => LogicCommand::Space {
                space_id: target.space,
                command: SpaceCommand::PlaceChannel {
                    channel_id: target.channel,
                    placing,
                },
            },
            Visibility::Private => LogicCommand::Channel {
                channel_id: target.channel,
                command: MurmureCommand::Place { placing },
            },
        });
        commands
    }
}

/// Say which category a channel went to, once the sidebar shows it there
/// (`MURMURE-996`). A refusal shows its own words, and no such line.
pub fn notify_placed<S>(
    toasts: Toasts,
    relay: MurmureRelay,
    ev: &UiEvent<S, crate::message::Murmure>,
) {
    let Some((channel, to)) = relay.moving.get_untracked() else {
        return;
    };
    if let UiEvent::ApiError {
        request: ambre_bus::ApiRequest::PlaceChannel,
        ..
    } = ev
    {
        return relay.moving.set(None);
    }
    let place = relay.sidebar.with_untracked(|s| {
        let there = s.placing_of(channel)?.category == Some(to);
        let space = s.place_of(channel)?.space()?;
        let held = s.categories_of(space).into_iter().find(|c| c.id == to)?;
        there.then_some(held.name)
    });
    let Some(category) = place else {
        return;
    };
    relay.moving.set(None);
    toasts.success(ambre_commands::trf!(
        "{name} is now in {category}.",
        name = relay.words_of(channel),
        category = category.as_str()
    ));
}

/// The name of `target` in the title: a public channel carries its hash.
fn title(relay: MurmureRelay, target: Target) -> String {
    ambre_commands::trf!(
        "Topic and category of {name}",
        name = relay.words_of(target.channel)
    )
}

/// The dialog of the topic and the category of a channel (`MURMURE-995`).
#[component]
pub fn PlacingDialog(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let state = relay.placing;
    let shown = Memo::new(move |_| state.with(State::target));
    let open = RwSignal::new(Openness::Closed);
    Effect::new(move |_| open.set(Openness::from_bool(shown.get().is_some())));
    let tell = move |msg| state.try_update(|s| s.update(msg)).flatten();
    let dismiss = move || {
        tell(Msg::Dismissed);
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let category = Id::<Category>::mint();
        if let Some(ask) = tell(Msg::Submitted { category }) {
            for command in relay.place(ask) {
                send.run(command);
            }
        }
    };
    let long = Memo::new(move |_| state.with(State::is_too_long));
    let creates = Memo::new(move |_| state.with(State::pick) == Pick::New);
    // The list is drawn anew for each channel, and never for a letter typed.
    let list = move || {
        shown.get()?;
        let (picks, held) = state.with_untracked(|s| (s.choices(), s.held().to_vec()));
        let words = |pick: &Pick| match pick {
            Pick::Held(id) => held
                .iter()
                .find(|c| c.id == *id)
                .map(|c| c.name.clone().into_string())
                .unwrap_or_default(),
            Pick::Outside => ambre_commands::tr!("No category").to_owned(),
            Pick::New => ambre_commands::tr!("New category...").to_owned(),
        };
        let choices = picks.iter().map(|p| ChoiceView::text(words(p))).collect();
        let rows = picks.clone();
        let selected = Signal::derive(move || {
            let pick = state.with(State::pick);
            rows.iter().position(|p| *p == pick).map(Pos::from_usize)
        });
        let on_pick = Callback::new(move |at: Pos<ChoiceRow>| {
            if let Some(pick) = at.to_index().and_then(|i| picks.get(i)) {
                tell(Msg::Picked(*pick));
            }
        });
        Some(view! {
            <ambre_chrome::Select
                label=ambre_commands::tr!("Category")
                choices=choices
                selected=selected
                on_pick=on_pick
            />
        })
    };
    let readers = move || {
        let target = shown.get()?;
        let space = relay.space_name(target.space);
        Some(match target.visibility {
            Visibility::Public => view! {
                <p class="murmure-create-hint">
                    {ambre_commands::trf!("Everyone in {space} sees both.", space = space)}
                </p>
            }
            .into_any(),
            Visibility::Private => view! {
                <p class="murmure-create-who">
                    <span class="murmure-entry-icon" data-kind="private" aria-hidden="true"></span>
                    <span>
                        <b>{ambre_commands::trf!(
                            "Only the members of {channel} see its topic and its category.",
                            channel = relay.words_of(target.channel)
                        )}</b>
                        " "
                        {ambre_commands::trf!(
                            "The rest of {space} does not learn that the channel exists.",
                            space = space
                        )}
                    </span>
                </p>
            }
            .into_any(),
        })
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| dismiss())
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-placing")}
        >
            <form class="murmure-new-channel" on:submit=submit>
                <h2>{move || shown.get().map(|target| title(relay, target))}</h2>
                <label class="murmure-field" data-refused=move || long.get().then_some("true")>
                    <span>{ambre_commands::tr!("Topic")}</span>
                    <input
                        class="murmure-placing-topic"
                        r#type="text"
                        autocomplete="off"
                        autofocus=true
                        placeholder=ambre_commands::tr!("What is this channel for?")
                        prop:value=move || state.with(|s| s.topic().to_owned())
                        on:input=move |ev| { tell(Msg::TopicTyped(event_target_value(&ev))); }
                        on:keydown=move |ev| ambre_chrome::enter_submits(&ev)
                    />
                </label>
                {move || long.get().then(|| view! {
                    <p class="murmure-join-note" data-tone="refused" role="alert">
                        {ambre_commands::tr!("This topic is too long.")}
                    </p>
                })}
                <div class="murmure-field">
                    <span>{ambre_commands::tr!("Category")}</span>
                    {list}
                </div>
                <Show when=move || creates.get()>
                    <label class="murmure-field">
                        <span>{ambre_commands::tr!("Name of the new category")}</span>
                        <input
                            class="murmure-placing-category"
                            r#type="text"
                            autocomplete="off"
                            prop:value=move || state.with(|s| s.named().to_owned())
                            on:input=move |ev| { tell(Msg::CategoryTyped(event_target_value(&ev))); }
                            on:keydown=move |ev| ambre_chrome::enter_submits(&ev)
                        />
                    </label>
                </Show>
                {readers}
                <div class="ambre-dialog-actions">
                    <button r#type="button" class="murmure-new-channel-cancel" on:click=move |_| dismiss()>
                        {ambre_commands::tr!("Cancel")}
                    </button>
                    <button
                        r#type="submit"
                        class="ambre-btn-primary"
                        prop:disabled=move || !state.with(State::can_submit)
                    >
                        {ambre_commands::tr!("Save")}
                    </button>
                </div>
            </form>
        </ambre_chrome::Dialog>
    }
}
