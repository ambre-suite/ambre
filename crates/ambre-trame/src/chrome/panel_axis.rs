//! The groups of the rows and columns section of the panel: the inserts of
//! an axis and its delete.

use ambre_chrome::{ActionButton, ActionFace, ActionGroup};
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;

use crate::ui::commands as registry;
use crate::ui::panel;

/// The trash of a lone delete of the panel, whatever glyph the command
/// draws in the bar and the menu (`CHROME-572`).
fn trash_of(_: &ambre_chrome::commands::Command) -> Option<icondata::Icon> {
    Some(icondata::LuTrash)
}

/// One group of the rows and columns section: its caption above its buttons
/// (`CHROME-420`). Each insert is a text action that leads with the icon of
/// its command and reads its direction (`CHROME-401`, `CHROME-404`). The
/// delete shows its trash alone, and its tooltip names the axis
/// (`CHROME-402`, `CHROME-422`, `CHROME-572`).
pub(super) fn axis_group(
    group: panel::AxisGroup,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    let find = |id| ambre_chrome::commands::find(registry::COMMANDS, id);
    let inserts = group
        .inserts
        .iter()
        .filter_map(|&(id, words)| find(id).map(|c| (c, words)))
        .map(|(c, words)| {
            view! {
                <ActionButton command=c icon_of=crate::chrome::icons::of on_command=on_command label=Some(words) />
            }
        })
        .collect_view();
    // The panel draws the trash of the mockup's panel, which stands alone.
    // The bar and the menu draw the band of the axis (`CHROME-572`).
    let delete = find(group.delete).map(|c| {
        view! {
            <ActionButton command=c icon_of=trash_of on_command=on_command face=ActionFace::Icon />
        }
    });
    view! { <ActionGroup caption=group.caption()>{inserts}{delete}</ActionGroup> }.into_any()
}
