//! The bar of the main actions over a message (the Murmure message list
//! spec, section 3).

use super::MurmureRelay;
use crate::Region;
use crate::ui::commands::{COMMANDS, REACT, REPLY, bar_actions};
use crate::ui::view::{BAR_TALL, CHANNEL_CANVAS, Pointing, RowBar, THREAD_CANVAS};
use ambre_chrome::{CommandTip, IconButton, IconLook, TabStop};
use ambre_core::{Commands, Css, Point, Px, StaticKey, View};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast as _;
use leptos::web_sys;

/// The canvas a region paints.
fn canvas_of(region: Region) -> Option<web_sys::Element> {
    let id = match region {
        Region::Channel => CHANNEL_CANVAS,
        Region::Thread => THREAD_CANVAS,
    };
    document().get_element_by_id(id.as_str())
}

/// Whether the pointer is still over the canvas of `region`, or over the bar.
pub fn pointing(region: Region) -> Pointing {
    let canvas = match region {
        Region::Channel => CHANNEL_CANVAS,
        Region::Thread => THREAD_CANVAS,
    };
    let under = format!("#{}:hover, .murmure-row-bar:hover", canvas.as_str());
    match document().query_selector(&under) {
        Ok(None) => Pointing::Left,
        _ => Pointing::Over,
    }
}

/// The icon of a main action.
fn icon_of(id: StaticKey<Commands>) -> icondata::Icon {
    match id {
        REACT => icondata::LuSmilePlus,
        REPLY => icondata::LuMessageSquare,
        _ => icondata::LuPencil,
    }
}

/// Names the message of the bar shown as the one the actions act on. With a
/// point, their menu opens there.
fn aim(relay: MurmureRelay, menu: Option<Point<Px<View>>>) {
    let target = relay.row_bar.with_untracked(|bar| {
        bar.as_ref().map(|bar| {
            let mut target = bar.target.clone();
            target.pressed = menu;
            target
        })
    });
    relay.target.set(target);
}

/// Lays `node` with its top right corner where `bar` names it.
fn lay(node: &web_sys::HtmlElement, bar: &RowBar) {
    let Some(canvas) = canvas_of(bar.region) else {
        return;
    };
    let rect = canvas.get_bounding_client_rect();
    let at = bar.corner.on_page(Point::new(
        Px::<Css>::new(rect.left() as f32),
        Px::<Css>::new(rect.top() as f32),
    ));
    let style = node.style();
    let _ = style.set_property("right", &format!("calc(100% - {}px)", at.x.get()));
    let _ = style.set_property("top", &format!("{}px", at.y.get()));
}

/// The bar over the message the pointer rests on, or the focused one: its
/// main actions, then the menu of them all. Each button runs the command the
/// menu runs, on the message of the bar.
///
/// One element serves the page and moves from row to row. It holds no button
/// while it shows over no message, and the stylesheet then hides it. Its
/// buttons stay out of the tab order: the keyboard and a screen reader open
/// the menu. The wheel over it moves the list under it.
#[component]
pub fn MessageBar(relay: MurmureRelay, on_command: Callback<StaticKey<Commands>>) -> impl IntoView {
    let node = NodeRef::<leptos::html::Div>::new();
    let buttons = move || -> Vec<AnyView> {
        relay.row_bar.with(|bar| {
            let Some(bar) = bar else {
                return Vec::new();
            };
            if let Some(node) = node.get_untracked() {
                lay(&node, bar);
            }
            // The menu opens under the bar, as a long press opens it under
            // the finger.
            let under = Point::new(bar.corner.x, bar.corner.y + BAR_TALL);
            let mut buttons = Vec::with_capacity(4);
            for id in bar_actions(&bar.target, relay.me()) {
                let Some(command) = ambre_commands::find(COMMANDS, id) else {
                    continue;
                };
                let run = move |()| {
                    aim(relay, None);
                    on_command.run(id);
                };
                let button = view! {
                    <IconButton
                        icon=icon_of(id)
                        tip=Signal::stored(CommandTip::of(command))
                        look=IconLook::Ghost
                        tab=TabStop::Skipped
                        on_press=Callback::new(run)
                    />
                };
                buttons.push(button.into_any());
            }
            let more = view! {
                <IconButton
                    icon=icondata::LuEllipsis
                    label=Signal::stored(ambre_commands::tr!("More actions").to_owned())
                    look=IconLook::Ghost
                    tab=TabStop::Skipped
                    on_press=Callback::new(move |()| aim(relay, Some(under)))
                />
            };
            buttons.push(more.into_any());
            buttons
        })
    };
    let wheel = move |ev: web_sys::WheelEvent| {
        // An event reads as its own options, so the copy scrolls the list as
        // far.
        let region = relay
            .row_bar
            .with_untracked(|bar| bar.as_ref().map(|bar| bar.region));
        if let Some(canvas) = region.and_then(canvas_of)
            && let Ok(copy) =
                web_sys::WheelEvent::new_with_event_init_dict("wheel", ev.unchecked_ref())
        {
            ev.prevent_default();
            let _ = canvas.dispatch_event(&copy);
        }
    };
    view! {
        <div
            node_ref=node
            class="murmure-row-bar"
            role="toolbar"
            aria-label=ambre_commands::tr!("Message actions")
            on:wheel=wheel
        >
            {buttons}
        </div>
    }
}
