//! What the panel and the context bar share over the selected arrows
//! (`toile-connectors`): the commands of a line, and whether each reads pressed.

pub(super) use crate::ui::arrow::{HEADS, LINES};
use crate::ui::style::StyleModel;
use ambre_chrome::{ActionButton, ActionFace, JoinedGroup, Pressed};
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;

/// Whether the button of `id` reads pressed: every selected arrow holds it.
pub(super) fn pressed(
    model: RwSignal<Option<StyleModel>>,
    id: StaticKey<Commands>,
) -> Signal<Pressed> {
    Signal::derive(move || {
        let on = model.with(|m| m.as_ref().and_then(|m| m.wire).is_some_and(|w| w.holds(id)));
        Pressed::from_bool(on)
    })
}

/// The commands `ids` of a line as one bar of icons. The ones the selected
/// arrows share read pressed (`TOILE-UI-559`).
pub(super) fn wire_bar(
    model: RwSignal<Option<StyleModel>>,
    on_command: Callback<StaticKey<Commands>>,
    label: &'static str,
    ids: &'static [StaticKey<Commands>],
) -> AnyView {
    let buttons: Vec<_> = ids
        .iter()
        .filter_map(|&id| {
            let command = ambre_chrome::commands::find(crate::ui::commands::COMMANDS, id)?;
            Some(view! {
                <ActionButton
                    command=command
                    icon_of=super::icon_of
                    on_command=on_command
                    face=ActionFace::Icon
                    pressed=Some(pressed(model, id))
                />
            })
        })
        .collect();
    view! { <JoinedGroup label=label>{buttons}</JoinedGroup> }.into_any()
}
