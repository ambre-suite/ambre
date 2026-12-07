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
/// that region. Attach opens the file picker of the browser, emoji the emoji
/// picker. Mention and send reach the region through the relay. None of the
/// first three sends the draft. A thread lays no attach: a reply carries no
/// file (the Murmure composer spec, the box of a thread).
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
    let attaches = region == Region::Channel;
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
                crate::platform::hand_file(relay, file);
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
    view! {
        <Show when=shown>
            <div class="murmure-composer-bar" data-region=match region {
                Region::Channel => "channel",
                Region::Thread => "thread",
            }>
                <Show when=move || attaches>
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
                </Show>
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
                    label=label(ambre_chrome::commands::tr!("Send", "Envoyer"))
                    look=IconLook::Ghost
                    size=ControlSize::Medium
                    class="murmure-composer-send"
                    on_press=Callback::new(move |()| relay.press_bar(region, BarPress::Send))
                />
            </div>
        </Show>
    }
}
