//! The choice of what a channel notifies of (the Murmure notifications spec,
//! section 3). The bell of the header and the menu of the channel open it.

use super::MurmureRelay;
use ambre_client_core::{NotifyLevel, SettingChange};
use ambre_core::{Flag as _, StaticKey};
use leptos::prelude::*;

/// What the user reads for `level`.
pub(super) fn title_of(level: NotifyLevel) -> &'static str {
    match level {
        NotifyLevel::All => ambre_commands::tr!("Every message"),
        NotifyLevel::Mentions => ambre_commands::tr!("Mentions"),
        NotifyLevel::Nothing => ambre_commands::tr!("Nothing"),
    }
}

/// What `level` does, under its title.
fn hint_of(level: NotifyLevel) -> &'static str {
    match level {
        NotifyLevel::All => ambre_commands::tr!("Each new message notifies."),
        NotifyLevel::Mentions => {
            ambre_commands::tr!("When someone writes your name, or to everyone.")
        }
        NotifyLevel::Nothing => {
            ambre_commands::tr!("Never, even for your name. The sidebar still counts.")
        }
    }
}

/// The word of `level` in the page, for the stylesheet and the tests.
const fn word_of(level: NotifyLevel) -> &'static str {
    level.as_str()
}

/// The dialog of the levels of one channel (`MURMURE-1015`). A choice applies
/// at once, on every device of the user, and the dialog stays until Close. So
/// a wrong press is one press away.
#[component]
pub(super) fn ChannelLevels(
    relay: MurmureRelay,
    on_setting: Callback<SettingChange>,
) -> impl IntoView {
    let asked = relay.levelling;
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    Effect::new(move |_| {
        open.set(ambre_chrome::Openness::from_bool(
            asked.with(Option::is_some),
        ))
    });
    let close = move || asked.set(None);
    let title = move || {
        asked.get().map(|channel| {
            ambre_commands::trf!(
                "Notifications of {channel}",
                channel = relay.words_of(channel)
            )
        })
    };
    let choices = move || {
        let channel = asked.get()?;
        let offered = relay.sidebar.with(|s| s.levels_offered(channel));
        let rows = offered
            .iter()
            .map(|&level| {
                let picked =
                    move || relay.sidebar.with(|s| s.level_read(channel)) == Some(level);
                view! {
                    <label class="ambre-heir murmure-level" data-level=word_of(level)>
                        <input
                            r#type="radio"
                            name="murmure-level"
                            prop:checked=picked
                            on:change=move |_| {
                                on_setting.run(SettingChange::ChannelLevel(channel, level));
                            }
                        />
                        <span class="murmure-level-words">
                            <b>{title_of(level)}</b>
                            <small>{hint_of(level)}</small>
                        </span>
                    </label>
                }
            })
            .collect_view();
        Some(rows)
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| close())
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-levels")}
            label=ambre_commands::tr!("Notifications")
        >
            <h2>{title}</h2>
            <div class="ambre-heirs" role="radiogroup" aria-label=ambre_commands::tr!("Notifications")>
                {choices}
            </div>
            <div class="ambre-dialog-actions">
                <button r#type="button" class="murmure-levels-close" on:click=move |_| close()>
                    {ambre_commands::tr!("Close")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}
