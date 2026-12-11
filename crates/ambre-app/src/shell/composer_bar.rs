// ambre-app/src/shell/composer_bar.rs
// ============================================================================
// The controls of the composer of a channel (the Murmure composer spec,
// section 3, the frame). The field is canvas content; the four controls are
// DOM buttons the stylesheet lays over the row the frame leaves at its foot.
// So each one carries its name and takes the focus. The page
// holds the file picker, so the controls live beside the shell, not in
// Murmure.
// ============================================================================

use ambre_chrome::Show;
use ambre_chrome::{ControlSize, IconButton, IconLook};
use ambre_murmure::Region;
use ambre_murmure::chrome::MurmureRelay;
use ambre_murmure::ui::composer::BarPress;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

/// Attach, emoji and mention, then send at the right end, over the foot of
/// the frame of the composer of `region`. They show while the pane shows
/// that region. A thread lays the same four, past its box (the Murmure
/// composer spec, the box of a thread).
///
/// Attach opens the file picker of the browser, and each file picked
/// reaches that region alone. Emoji opens the emoji picker. Mention and send
/// reach the region through the relay. None of the first three sends the
/// draft.
#[component]
pub(super) fn ComposerBar(
    /// The pane, the emoji picker and the region's presses.
    relay: MurmureRelay,
    /// The region whose composer the controls lie over.
    region: Region,
) -> impl IntoView {
    // The card of a space with no channel takes the place of the channel and its composer.
    let ready = relay.ready_space();
    let shown = move || match region {
        Region::Channel => {
            relay.pane.get().shown_channel().is_some() && ready.with(Option::is_none)
        }
        Region::Thread => matches!(relay.pane.get(), ambre_murmure::MurmurePane::Thread { .. }),
    };
    let input = NodeRef::<leptos::html::Input>::new();
    // Each file picked joins the draft as a dropped one does, then the field
    // forgets it, so the same file can be picked again.
    let picked = move |ev: leptos::ev::Event| {
        let Some(el) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        if let Some(files) = el.files() {
            for file in (0..files.length()).filter_map(|i| files.get(i)) {
                crate::platform::hand_file(relay, region, file);
            }
        }
        el.set_value("");
    };
    let attach = move |()| {
        if let Some(el) = input.get_untracked() {
            el.click();
        }
    };
    let label = |words: &'static str| Signal::stored(words.to_owned());
    // A send the storage cap refused turns Send into Retry, an ordinary
    // send of the draft given back (the Murmure composer spec).
    let held = move || {
        region == Region::Channel
            && relay.capped.with(|c| {
                c.is_some_and(|(channel, _)| {
                    relay.pane.with(|p| p.shown_channel() == Some(channel))
                })
            })
    };
    let send_label = Signal::derive(move || {
        if held() {
            ambre_chrome::commands::tr!("Send again", "Renvoyer")
        } else {
            ambre_chrome::commands::tr!("Send", "Envoyer")
        }
        .to_owned()
    });
    view! {
        <Show when=shown>
            <div class="murmure-composer-bar" data-held=move || held().then_some("") data-region=match region {
                Region::Channel => "channel",
                Region::Thread => "thread",
            }>
                <input
                    node_ref=input
                    class="murmure-composer-files"
                    type="file"
                    multiple=true
                    tabindex="-1"
                    aria-hidden="true"
                    on:change=picked
                />
                <IconButton
                    icon=icondata::LuPlus
                    label=label(ambre_chrome::commands::tr!("Attach a file", "Joindre un fichier"))
                    look=IconLook::Ghost
                    size=ControlSize::Medium
                    class="murmure-composer-attach"
                    on_press=Callback::new(attach)
                />
                <IconButton
                    icon=icondata::LuSmile
                    label=label(ambre_chrome::commands::tr!("Insert an emoji", "Ins\u{e9}rer un \u{e9}moji"))
                    look=IconLook::Ghost
                    size=ControlSize::Medium
                    class="murmure-composer-emoji"
                    on_press=Callback::new(move |()| relay.ask_emoji(region))
                />
                <IconButton
                    icon=icondata::LuAtSign
                    label=label(ambre_chrome::commands::tr!("Mention someone", "Mentionner quelqu\u{2019}un"))
                    look=IconLook::Ghost
                    size=ControlSize::Medium
                    class="murmure-composer-mention"
                    on_press=Callback::new(move |()| relay.press_bar(region, BarPress::Mention))
                />
                <IconButton
                    icon=icondata::LuSend
                    label=send_label
                    look=IconLook::Ghost
                    size=ControlSize::Medium
                    class="murmure-composer-send"
                    on_press=Callback::new(move |()| relay.press_bar(region, BarPress::Send))
                >
                    <span class="murmure-retry">{ambre_chrome::commands::tr!("Retry", "R\u{e9}essayer")}</span>
                </IconButton>
            </div>
        </Show>
    }
}

/// The banner of a send the storage cap refused, over the composer of the
/// channel (the Murmure composer spec). It says the message is not sent, and
/// whose storage is full. The user's own offers Free space, which opens the
/// documents. That of the owner of the refused document offers no action.
/// The composer leaves it room over its frame, so it hides no message.
#[component]
pub(super) fn CapLine(
    /// The refused send, and where the composer leaves the banner room.
    relay: MurmureRelay,
) -> impl IntoView {
    let docs = use_context::<crate::Wiring>().map(|w| w.docs);
    let whose = move |document| {
        let owner = docs.and_then(|docs| {
            docs.with(|list| {
                list.iter()
                    .find(|d| d.document_id == document)
                    .and_then(|d| d.owner)
            })
        });
        crate::CapHold::of(owner, relay.me())
    };
    move || {
        let (channel, document) = relay.capped.get()?;
        if relay.pane.with(|p| p.shown_channel() != Some(channel)) {
            return None;
        }
        let mine = whose(document) == crate::CapHold::Mine;
        let words = if mine {
            ambre_chrome::commands::tr!(
                "Not sent: your storage is full. Delete a document you own to free space.",
                "Non envoy\u{e9}\u{a0}: votre stockage est plein. Supprimez un document dont vous \u{ea}tes propri\u{e9}taire pour lib\u{e9}rer de l'espace."
            )
        } else {
            ambre_chrome::commands::tr!(
                "Not sent: the storage of the owner of this channel is full. Ask them to free space.",
                "Non envoy\u{e9}\u{a0}: le stockage du propri\u{e9}taire de ce canal est plein. Demandez-lui de lib\u{e9}rer de l'espace."
            )
        };
        // The documents are the home, which the router opens in place.
        let free = mine.then(|| {
            view! {
                <a class="murmure-capline-act" href="/">
                    {ambre_chrome::commands::tr!("Free space", "Lib\u{e9}rer de l'espace")}
                </a>
            }
        });
        Some(view! {
            <div
                class="murmure-capline"
                role="alert"
                style:bottom=move || format!("{}px", relay.cap_band.get().get())
            >
                <leptos_icons::Icon icon=icondata::LuCircleAlert />
                <span class="murmure-capline-words">{words}</span>
                {free}
            </div>
        })
    }
}
