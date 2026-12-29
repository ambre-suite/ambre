//! What the page shows of the link its user opened, in place of a channel: a
//! refusal, or the public channel to join.

use crate::chrome::MurmureRelay;
use crate::message::LogicCommand;
use crate::ui::message_link::LinkAnswer;
use leptos::prelude::*;

/// The page of a link the user cannot follow yet. A channel of the user opens
/// at once, and shows no page (`MURMURE-351`). It goes once the user opens
/// another channel.
#[component]
pub fn LinkPage(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let answer = relay.link_answer();
    Effect::new(move |_| {
        if answer.get() == Some(LinkAnswer::Open) {
            for command in relay.follow_link() {
                send.run(command);
            }
        }
    });
    // The first run reads the pane the link found the page on.
    Effect::new(move |ran: Option<()>| {
        let elsewhere = relay.pane.get().shown_channel().is_some_and(|shown| {
            relay
                .arriving
                .with_untracked(|link| link.is_some_and(|link| link.channel != shown))
        });
        if ran.is_some() && elsewhere {
            relay.arriving.set(None);
        }
    });
    let join = move || {
        if let Some(link) = relay.arriving.get_untracked()
            && let Some(command) = relay.select(link.channel)
        {
            send.run(command);
        }
    };
    move || {
        let (kind, title, hint, joins) = match answer.get()? {
            LinkAnswer::Waiting | LinkAnswer::Open => return None,
            LinkAnswer::Refused => (
                "private",
                ambre_commands::tr!("You cannot open this message").to_owned(),
                ambre_commands::tr!(
                    "Its channel does not exist, or you are not a member of it. Ask the person who sent you the link."
                ),
                false,
            ),
            LinkAnswer::Join { name } => (
                "public",
                match name {
                    Some(name) => {
                        ambre_commands::trf!("You have not joined #{}", name.as_str())
                    }
                    None => ambre_commands::tr!("You have not joined this channel").to_owned(),
                },
                ambre_commands::tr!(
                    "Join it to see the message. The members of the channel will see that you joined."
                ),
                true,
            ),
        };
        Some(view! {
            <section class="murmure-ready murmure-gone murmure-link-page" role="status">
                <div class="murmure-ready-card">
                    <span class="murmure-entry-icon" data-kind=kind aria-hidden="true"></span>
                    <h2>{title}</h2>
                    <p>{hint}</p>
                    {joins.then(|| view! {
                        <button
                            r#type="button"
                            class="ambre-btn-primary murmure-link-join"
                            on:click=move |_| join()
                        >
                            {ambre_commands::tr!("Join and open the message")}
                        </button>
                    })}
                    // A phone shows this page in place of the list.
                    <button
                        r#type="button"
                        class="ambre-btn-secondary murmure-gone-back"
                        on:click=move |_| relay.arriving.set(None)
                    >
                        {ambre_commands::tr!("Back")}
                    </button>
                </div>
            </section>
        })
    }
}
