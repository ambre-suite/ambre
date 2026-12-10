//! The message search of the command bar and its result groups.

use super::{MurmureRelay, SearchGroup, coverage};
use crate::message::LogicCommand;
use ambre_chrome::Show;
use ambre_core::Validated;
use leptos::prelude::*;

/// The heading of the matches of a channel with no name read yet.
const UNNAMED_CHANNEL: ambre_commands::TitleWords =
    ambre_commands::words!("Unnamed channel", "Canal sans nom");

/// The search box of the command bar, open on the find chord (`MURMURE-213`).
/// Each change of its words asks the Logic thread, and the answer lists the
/// matches by channel under the coverage line (`MURMURE-149`). Escape closes
/// it, and a match opens its channel. `send` carries what the relay answers.
#[component]
pub fn MessageSearch(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let input = NodeRef::<leptos::html::Input>::new();
    // The box takes the caret as it opens, and again on each find chord.
    Effect::new(move |_| {
        if relay
            .search
            .with(|s| s.open == ambre_chrome::Openness::Open)
            && let Some(el) = input.get()
        {
            let _ = el.focus();
        }
    });
    let groups = relay.search_groups();
    let answered = move || relay.search.with(|s| !s.query.trim().is_empty());
    let on_input = move |ev| {
        if let Some(command) = relay.search_for(event_target_value(&ev)) {
            send.run(command);
        }
    };
    let on_keydown = move |ev: leptos::ev::KeyboardEvent| {
        if ev.key() == "Escape" {
            relay.close_search();
        }
    };
    view! {
        <Show when=move || relay.search.with(|s| s.open == ambre_chrome::Openness::Open)>
            <div class="murmure-search" role="search">
                <input
                    node_ref=input
                    class="murmure-search-field"
                    type="search"
                    aria-label=ambre_commands::shown(&crate::ui::commands::SEARCH_TITLE)
                    placeholder=ambre_commands::shown(&crate::ui::commands::SEARCH_TITLE)
                    prop:value=move || relay.search.with(|s| s.query.clone())
                    on:input=on_input
                    on:keydown=on_keydown
                />
                <Show when=answered>
                    <div class="murmure-search-results">
                        <p class="murmure-search-coverage">
                            {move || relay.search.with(|s| coverage(&s.channels))}
                        </p>
                        {move || {
                            groups
                                .get()
                                .into_iter()
                                .map(|group| search_group_view(relay, send, group))
                                .collect_view()
                        }}
                    </div>
                </Show>
            </div>
        </Show>
    }
}

fn search_group_view(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    group: SearchGroup,
) -> impl IntoView {
    let channel = group.channel_id;
    view! {
        <section class="murmure-search-group">
            <h3 class="murmure-search-channel">
                {group.name.map_or_else(|| ambre_commands::shown(&UNNAMED_CHANNEL).to_owned(), Validated::into_string)}
                <span class="murmure-search-segments">{group.coverage}</span>
            </h3>
            <ul>
                {group
                    .matches
                    .into_iter()
                    .map(|(at, text)| {
                        view! {
                            <li>
                                <button
                                    r#type="button"
                                    class="murmure-search-match"
                                    on:click=move |_| {
                                        if let Some(command) = relay.choose_result(channel, at) {
                                            send.run(command);
                                        }
                                    }
                                >
                                    {text}
                                </button>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        </section>
    }
}
