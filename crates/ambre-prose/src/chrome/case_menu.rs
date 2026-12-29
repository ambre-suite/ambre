//! The case button of the Text section (`PROSE-UI-727`).

use ambre_commands::find;
use leptos::prelude::*;

use super::{ProseSignals, icon_of};
use crate::ui::commands::{CASE_MENU, CHANGE_CASE, COMMANDS};

/// The button after the marks, and its menu of the four cases. The tooltip
/// tells the keys that go from one case to the next.
pub(super) fn case_menu(signals: ProseSignals) -> AnyView {
    let commands = CASE_MENU
        .into_iter()
        .filter_map(|id| find(COMMANDS, id))
        .collect();
    view! {
        <ambre_chrome::CreationMenu
            icon=icondata::LuCaseSensitive
            label=ambre_commands::tr!("Change case")
            named=find(COMMANDS, CHANGE_CASE)
            commands=commands
            resolve=icon_of
            size=ambre_chrome::ControlSize::Medium
            look=ambre_chrome::IconLook::Outlined
            run=Callback::new(move |id| signals.format.set(Some(id)))
        />
    }
    .into_any()
}
