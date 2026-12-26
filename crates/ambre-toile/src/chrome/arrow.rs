//! What the panel and the context bar share over the selected arrows
//! (`toile-connectors`): the commands of a line, and whether each reads pressed.

pub(super) use crate::ui::arrow::{HEADS, LINES};
use crate::ui::style::StyleModel;
use ambre_chrome::Pressed;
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
