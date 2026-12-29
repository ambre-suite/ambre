//! The dialog that says who made a saved copy the relay threw away, and whose
//! device refused it (the Murmure segments spec).

use super::MurmureRelay;
use ambre_chrome::{Openness, Show};
use ambre_core::id::{Id, User};
use ambre_core::{Flag as _, StaticKey};
use leptos::prelude::*;

/// The details of a saved copy thrown away (`MURMURE-1003`). It names who made
/// the copy and whose device refused it the same way: either can be wrong.
/// It decides nothing, so its one control closes it.
#[component]
pub fn RefusedCopyDialog(relay: MurmureRelay) -> impl IntoView {
    let shown = RwSignal::new(Openness::Closed);
    Effect::new(move |_| {
        let copy = relay.refused_copy.get();
        shown.set(Openness::from_bool(copy.is_some()));
    });
    let close = move || relay.refused_copy.set(None);
    let who = move || {
        let copy = relay.refused_copy.get()?;
        Some(view! {
            <ul>
                {person(relay, copy.author, ambre_commands::tr!("Made the copy"))}
                {person(relay, copy.reporter, ambre_commands::tr!("Reported it"))}
            </ul>
        })
    };
    view! {
        <ambre_chrome::Dialog
            open=shown
            on_close=Callback::new(move |()| close())
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-refused-copy")}
            label=ambre_commands::tr!("A saved copy did not match")
        >
            <h2>{ambre_commands::tr!("A saved copy did not match")}</h2>
            <p>
                {ambre_commands::tr!("A copy lets a newcomer open the channel quickly. This one was not the same as the messages, so it was thrown away and another device will make a new one.")}
                " "
                <strong>{ambre_commands::tr!("Every message is still here.")}</strong>
            </p>
            {who}
            <p class="murmure-refused-hint">
                {ambre_commands::tr!("Once is often a device that was behind.")}
                <Show when=move || relay.shows_space_channel().get()>
                    " "
                    {ambre_commands::tr!("If the same name comes back often, tell an owner of the space.")}
                </Show>
            </p>
            <div class="ambre-dialog-actions">
                <button r#type="button" class="murmure-refused-close" on:click=move |_| close()>
                    {ambre_commands::tr!("Close")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}

/// The row of `user` with what they did, none for a member the page cannot
/// name.
fn person(relay: MurmureRelay, user: Option<Id<User>>, did: &'static str) -> impl IntoView {
    let user = user?;
    let name = relay.member_name(user)?;
    let words = name.as_str().to_owned();
    Some(view! {
        <li class="murmure-member">
            <ambre_chrome::Avatar name=name color=ambre_draw::peer_rgb(&user) user=Some(user) />
            <span class="murmure-member-who">
                <span class="murmure-member-name">{words}</span>
                <small>{did}</small>
            </span>
        </li>
    })
}
