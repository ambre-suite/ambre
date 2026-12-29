//! A button of one icon, whose tooltip a hover, the focus and a long press
//! each show.

use ambre_commands::{KeyBinding, Reach};
use ambre_core::{Availability, Css, Point, Px};
use leptos::prelude::*;
use leptos_icons::Icon;

use super::place::{below, fixed_origin};
use crate::format::Pressed;
use crate::menu::Openness;
use crate::tip::{LONG_PRESS, PointerKind, Press, PressEnd, TIP_DWELL, next_tip};
use crate::{ControlSize, IconLook, TabStop};

/// A button that shows one icon in a box of one size. A tooltip shows its
/// name, its chord and its line of description under the pointer and the
/// keyboard focus (`CHROME-185`, `CHROME-187`). On a touch screen, a long
/// press shows the tooltip in place of the press (`CHROME-188`).
///
/// The name is the accessible name too. The chord and the description are its
/// accessible description, so a screen reader hears what the tooltip shows
/// (`CHROME-189`). A command's icon takes its words from a
/// [`CommandTip`](crate::CommandTip) (`CHROME-186`).
///
/// `tip` names the command the icon reaches. It gives the name, the chord, the description and
/// the reach, in place of `label`, `chord`, `description` and `reach`. It may follow a
/// state: a toggle names the command its press runs now (`CHROME-256`).
///
/// `pressed` makes it a toggle. `checked` makes it one radio of a group, as a
/// segment of a [`SegmentBar`] is. `expanded` makes it the opener of a list or
/// a panel. `reach` is the id of the command or the property it reaches
/// (`CHROME-207`). The icon and the name may follow a state, as a toggle whose
/// press does the opposite does. `class` names the button for the stylesheet
/// of its application and for its tests.
///
/// `tab` takes it out of the tab order, for a button whose command the
/// keyboard reaches another way.
#[component]
pub fn IconButton(
    #[prop(into)] icon: Signal<icondata::Icon>,
    #[prop(optional, into)] label: Option<Signal<String>>,
    #[prop(optional, into)] tip: Option<Signal<crate::CommandTip>>,
    on_press: Callback<()>,
    #[prop(optional_no_strip)] chord: Option<KeyBinding>,
    #[prop(optional_no_strip)] description: Option<
        ambre_core::Validated<ambre_commands::CommandDescription>,
    >,
    #[prop(optional_no_strip)] pressed: Option<Signal<Pressed>>,
    #[prop(optional_no_strip)] checked: Option<Signal<crate::Checked>>,
    #[prop(optional_no_strip)] expanded: Option<Signal<Openness>>,
    #[prop(optional, into)] availability: Option<Signal<Availability>>,
    #[prop(optional)] size: ControlSize,
    #[prop(optional)] look: IconLook,
    #[prop(optional)] tab: TabStop,
    #[prop(optional_no_strip)] reach: Option<Reach>,
    #[prop(optional)] class: Option<&'static str>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let tip_at = RwSignal::new(None::<Point<Px<Css>>>);
    let press = StoredValue::new(Press::Idle);
    let wait = StoredValue::new(None::<TimeoutHandle>);
    let node = NodeRef::<leptos::html::Button>::new();
    // The tooltip hangs under the button, in the frame of whatever holds its
    // fixed box: the viewport, or a floating bar a transform centres.
    let show = move || {
        if let Some(el) = node.get_untracked() {
            let (at, origin) = (below(&el), fixed_origin(&el));
            tip_at.try_set(Some(Point {
                x: at.x - origin.x,
                y: at.y - origin.y,
            }));
        }
    };
    let hide = move || {
        tip_at.try_set(None);
    };
    let cancel_wait = move || {
        if let Some(handle) = wait.try_get_value().flatten() {
            handle.clear();
        }
        wait.try_set_value(None);
    };
    on_cleanup(cancel_wait);
    // A touch starts the wait of a long press; the end of the wait shows the
    // tooltip if the touch still holds the icon.
    let down = move |ev: web_sys::PointerEvent| {
        cancel_wait();
        let next = Press::down(PointerKind::of(&ev));
        press.set_value(next);
        if next == Press::Pending {
            let handle = set_timeout_with_handle(
                move || {
                    let held = press.try_get_value().map(Press::waited);
                    if let Some(held) = held {
                        press.try_set_value(held);
                    }
                    if held == Some(Press::Held) {
                        show();
                    }
                },
                LONG_PRESS,
            );
            wait.set_value(handle.ok());
        }
    };
    // The finger lifts. A long press keeps its tooltip a moment, so the
    // person reads it with the finger away.
    let lift = move || {
        cancel_wait();
        let next = press.get_value().lifted();
        press.set_value(next);
        if next == Press::Held {
            set_timeout(hide, TIP_DWELL);
        }
    };
    let class = class.map_or_else(
        || "ambre-icon-button".to_owned(),
        |c| format!("ambre-icon-button {c}"),
    );
    // A tip gives every word of the tooltip, and follows its signal; the plain props are fixed.
    let name = move || match (tip, label) {
        (Some(tip), _) => tip.with(|t| t.title().as_str().to_owned()),
        (None, Some(label)) => label.get(),
        (None, None) => String::new(),
    };
    let chord_now = move || tip.map_or(chord, |tip| tip.with(crate::CommandTip::chord));
    // The chip the tooltip shows and a screen reader hears: a two-step chord
    // or a slash word too, which `aria-keyshortcuts` cannot name.
    let chip_now = move || {
        tip.map_or(chord.map(ambre_commands::Chip::Chord), |tip| {
            tip.with(crate::CommandTip::chip)
        })
    };
    let description = StoredValue::new(description);
    let line = move || match tip {
        Some(tip) => tip.with(|t| t.description().map(|d| d.as_str().to_owned())),
        None => description.with_value(|d| d.as_ref().map(|d| d.as_str().to_owned())),
    };
    let reach_now = move || tip.map_or(reach, |tip| Some(tip.with(crate::CommandTip::reach)));
    let spoken = move || {
        let parts: Vec<String> = chip_now()
            .map(|c| c.to_string())
            .into_iter()
            .chain(line())
            .collect();
        parts.join(". ")
    };
    let described = (tip.is_some() || chord.is_some() || description.with_value(Option::is_some))
        .then(|| format!("ambre-tip-{}", next_tip()));
    let described_by = described.clone();
    let described_by = move || described_by.clone().filter(|_| !spoken().is_empty());
    view! {
        <button
            r#type="button"
            class=class
            node_ref=node
            tabindex=(tab == TabStop::Skipped).then_some("-1")
            data-size=size.as_str()
            data-look=look.as_str()
            data-reach=move || reach_now().map(|r| r.marker())
            aria-label=name
            aria-describedby=described_by
            aria-keyshortcuts=move || chord_now().map(|c| c.to_string())
            aria-pressed=move || pressed.map(|p| p.get().aria())
            role=checked.map(|_| "radio")
            aria-checked=move || checked.map(|c| c.get().aria())
            aria-expanded=move || expanded.map(|e| e.get().aria())
            disabled=move || availability.is_some_and(|a| a.get() == Availability::Disabled)
            on:mousedown=move |ev| ev.prevent_default()
            on:pointerdown=down
            on:pointerup=move |_| lift()
            on:pointercancel=move |_| lift()
            on:pointerenter=move |ev: web_sys::PointerEvent| {
                if PointerKind::of(&ev) == PointerKind::Hover {
                    show();
                }
            }
            on:pointerleave=move |ev: web_sys::PointerEvent| {
                if PointerKind::of(&ev) == PointerKind::Hover {
                    hide();
                }
            }
            on:contextmenu=move |ev| {
                // The platform menu of a long press would cover the tooltip.
                if press.get_value() != Press::Idle {
                    ev.prevent_default();
                }
            }
            on:focus=move |_| show()
            on:blur=move |_| hide()
            on:click=move |_| {
                let end = press.get_value().click();
                press.set_value(Press::Idle);
                if end == PressEnd::KeepTip {
                    return;
                }
                hide();
                on_press.run(());
            }
        >
            <Icon icon=icon />
            {children.map(|c| c())}
            <span
                class="ambre-tip"
                role="tooltip"
                aria-hidden="true"
                data-shown=move || if tip_at.get().is_some() { "true" } else { "false" }
                style:left=move || tip_at.get().map(|p| format!("{}px", p.x.get()))
                style:top=move || tip_at.get().map(|p| format!("{}px", p.y.get()))
            >
                <span class="ambre-tip-head">
                    <span class="ambre-tip-name">{name}</span>
                    {move || chip_now().map(|c| view! { <crate::Kbd binding=c /> })}
                </span>
                {move || line().map(|l| view! { <span class="ambre-tip-description">{l}</span> })}
            </span>
            {described.map(|id| view! { <span id=id hidden>{spoken}</span> })}
        </button>
    }
    .into_any()
}
