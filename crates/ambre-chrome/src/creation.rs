// ambre-chrome/src/creation.rs
// ============================================================================
// The creation bar: one bar of the commands that add something to the
// document. It is the same in Prose, Trame and Toile (`ambre-spec-shell.md`
// section 2, `CHROME-152`, `CHROME-153`). The bar shows every command its
// table homes in the creation bar, in the order of the table, and no other.
// It floats centred at the bottom of the content cell, and publishes the box
// it covers (`CHROME-171`).
//
// One component serves the three applications. It takes the table and a
// resolver of icons, never a type of an application, so it compiles once.
// ============================================================================

use ambre_client_core::cover::{Cover, Surface};
use ambre_commands::{Command, Home};
use ambre_core::{Commands, StaticKey};
use leptos::html;
use leptos::prelude::*;

/// The commands `table` homes in the creation bar, in the order of the table.
#[must_use]
pub fn creation_entries(table: &'static [Command]) -> Vec<&'static Command> {
    table
        .iter()
        .filter(|c| c.home == Home::CreationBar)
        .collect()
}

/// A view an application draws in place of the plain button of one command.
/// The board draws the colour picker of its sticky note this way. The
/// view carries the reach of that command, so the bar still names it.
#[derive(Clone)]
pub struct CreationSlot {
    /// The command the view stands for.
    pub command: StaticKey<Commands>,
    /// The view the bar draws in its place.
    pub view: ViewFn,
}

/// The creation bar of a page. `table` is the whole table of the booted
/// application, and the bar keeps its creation entries alone. `resolve` gives
/// the glyph of a command. `armed` names the current mode, which reads pressed
/// on the accent (`CHROME-286`). The bar draws one rule, before the command
/// `rule_before` names, and no other: the mockup draws none in Prose and
/// Trame (`CHROME-289`). A table that homes nothing in the bar lays out no
/// bar, and covers nothing.
#[component]
pub fn CreationBar(
    table: &'static [Command],
    resolve: fn(&Command) -> Option<icondata::Icon>,
    on_command: Callback<StaticKey<Commands>>,
    cover: RwSignal<Cover>,
    #[prop(optional_no_strip)] armed: Option<Signal<Option<StaticKey<Commands>>>>,
    #[prop(optional)] slots: Vec<CreationSlot>,
    #[prop(optional)] rule_before: Option<StaticKey<Commands>>,
) -> impl IntoView {
    let entries = creation_entries(table);
    let access = crate::PageAccess::here();
    let node = NodeRef::<html::Div>::new();
    crate::cover::watch_fixed(node, Surface::CreationBar, cover);
    // The bar follows the role of the user (`CHROME-699`). A reason reads the
    // selection, so the bar follows the answers, not what they read: drawn
    // again under a press, it would lose the click (`CHROME-752`).
    let offered = Memo::new(move |_| {
        entries
            .iter()
            .filter(|command| access.offers(command.id))
            .map(|command| (command.id, access.why_off(command.id)))
            .collect::<Vec<_>>()
    });
    move || {
        let buttons = offered
            .get()
            .into_iter()
            .filter_map(|(id, reason)| Some((ambre_commands::find(table, id)?, reason)))
            .map(|(command, reason)| {
                let id = command.id;
                let rule = (rule_before == Some(id)).then(|| view! { <span class="sep"></span> });
                let slot = slots
                    .iter()
                    .find(|s| s.command == id)
                    .map(|s| s.view.clone());
                // A bar with no current mode sets no `aria-pressed` at all, as
                // the mockup marks no button of Trame.
                let pressed = armed.map(|armed| {
                    Signal::derive(move || crate::Pressed::from_bool(armed.get() == Some(id)))
                });
                // A command with no place where the caret is stays off,
                // under a name that says why (`CHROME-709`).
                let button = match slot {
                    Some(view) => view.run(),
                    None if reason.is_some() => view! {
                        <crate::IconButton
                            icon=resolve(command).unwrap_or(icondata::LuBan)
                            label=reason.map(|why| ambre_commands::shown(&why).to_owned()).unwrap_or_default()
                            reach=Some(ambre_commands::Reach::Command(id))
                            availability=Signal::stored(crate::Availability::Disabled)
                            size=crate::ControlSize::Large
                            look=crate::IconLook::Ghost
                            on_press=Callback::new(|()| ())
                        />
                    }
                    .into_any(),
                    None => view! {
                        <crate::CommandButton
                            command=command
                            icon=resolve(command)
                            on_command=on_command
                            pressed=pressed
                            size=crate::ControlSize::Large
                            look=crate::IconLook::Ghost
                        />
                    }
                    .into_any(),
                };
                view! { {rule} {button} }
            })
            .collect::<Vec<_>>();
        (!buttons.is_empty()).then(|| {
        view! {
            <div class="ambre-creation-bar" role="toolbar" aria-label=ambre_commands::tr!("Creation bar") node_ref=node>
                {buttons}
            </div>
        }
    })
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "creation_tests.rs"]
mod tests;
