// ambre-toile/src/chrome/palette.rs
// ============================================================================
// The board's creation bar (`toile-tools`, `CHROME-152`), wasm-only. The board
// lays out the shared `ambre_chrome::CreationBar` over its own table. The modes
// come first, then Insert, a rule, Draw and the comment (`CHROME-288`,
// `CHROME-289`).
//
// Shapes arms the last shape used, and its arrow opens the nine (`CHROME-291`).
// Insert opens a menu of the slide, the picture and the two embeds, and Draw a
// menu of the pen and the highlighter (`CHROME-389`, `CHROME-390`). Exactly one tool reads pressed: the shared `RwSignal<Tool>`
// names it, and Draw reads pressed for either of its tools. A press on a tool
// arms it, and a press on an insert runs its command.
//
// A menu is a slot of the bar. The slot of its first member draws the button
// and the menu; the slot of every other member draws nothing. The items stay
// in the page while the menu is closed, hidden, so the bar still names every
// command it homes (`CHROME-152`).
//
// The Sticky button is a split affordance. Clicking it opens a small colour popover
// of pastel swatches, and picking a swatch arms `Tool::Sticky(colour)`. The next
// click then places notes in that colour (folded into `CreateElement.fill`,
// `toile-elements`). The bar draws it in place of the plain button of its
// command.
//
// The active tool is UI-only, canvas-local state (`toile-tools`): it is NOT a
// `ToileCommand`. The bar writes a shared `RwSignal<Tool>` that the canvas
// `ToileView` applies each frame; the keyboard chords (`ui::palette::bind_tool_keys`)
// write the very same signal. The pure command surface (ids, key chords, the id ->
// Tool map, the swatch set) lives in the always-compiled, host-tested `ui::palette`.
// ============================================================================

use ambre_chrome::Show;
use ambre_core::{Commands, StaticKey};
use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::message::{DrawnShape, PathType};
use crate::ui::Tool;
use crate::ui::commands as registry;
use crate::ui::palette::{
    CreationMenu, STICKY_SWATCHES, TOOL_CONNECTOR, TOOL_PEN, TOOL_STICKY, arrow_offered,
    command_for_tool, shape_offered, tool_for_command,
};
use crate::ui::tool::ArrowPick;

use super::icons;

/// The Sticky button + its colour popover (`toile-tools`). Clicking the button
/// opens the popover; picking a pastel swatch arms `Tool::Sticky(colour)` (which
/// remembers the colour for the next note) and closes it. `aria-pressed` reads
/// active for any `Sticky(_)` regardless of colour. The popover dismisses on any
/// pointer-down outside the control, such as a click on the canvas or on another
/// tool.
fn sticky_button(active: RwSignal<Tool>) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    // The button draws the glyph of the mockup alone, with no colour strip
    // under it: the swatches show the colour the next note takes (`CHROME-294`).
    let is_active = move || matches!(active.get(), Tool::Sticky(_));
    // The words of the button are the ones the command describes (`CHROME-186`).
    let tip =
        ambre_commands::find(registry::COMMANDS, TOOL_STICKY).map(ambre_chrome::CommandTip::of);

    // Close on any pointer-down outside the control (mirrors `ambre_chrome::
    // ColorPopover`): the wrapper node lets us tell inside from outside.
    let root_ref = NodeRef::<html::Span>::new();
    let handle = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if open.get_untracked() == ambre_chrome::Openness::Closed {
            return;
        }
        let inside = root_ref
            .get_untracked()
            .zip(ev.target())
            .and_then(|(root, target)| target.dyn_into::<web_sys::Node>().ok().map(|n| (root, n)))
            .is_some_and(|(root, node)| root.contains(Some(&node)));
        if !inside {
            open.set(ambre_chrome::Openness::Closed);
        }
    });
    on_cleanup(move || handle.remove());

    view! {
        <span class="ambre-color" node_ref=root_ref>
            {tip.map(|tip| view! {
                <ambre_chrome::IconButton
                    icon=icons::NOTE
                    label=tip.title().as_str().to_owned()
                    chord=tip.chord()
                    description=tip.description().cloned()
                    reach=Some(tip.reach())
                    pressed=Some(Signal::derive(move || ambre_chrome::Pressed::from_bool(is_active())))
                    expanded=Some(open.into())
                    size=ambre_chrome::ControlSize::Large
                    look=ambre_chrome::IconLook::Ghost
                    on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
                />
            })}
            <Show when=move || open.get() == ambre_chrome::Openness::Open fallback=|| ()>
                <div class="ambre-color-popover">
                    <div class="swatches">
                        {STICKY_SWATCHES
                            .iter()
                            .map(|&card| {
                                view! {
                                    <button
                                        r#type="button"
                                        aria-label=card.rgb().to_string()
                                        style:background-color=card.rgb().to_string()
                                        on:mousedown=move |ev| ev.prevent_default()
                                        on:click=move |_| {
                                            active.set(Tool::Sticky(card));
                                            open.set(ambre_chrome::Openness::Closed);
                                        }
                                    ></button>
                                }
                            })
                            .collect_view()}
                    </div>
                </div>
            </Show>
        </span>
    }
}

/// The last shape and the last arrow used, which the two split buttons show.
#[derive(Clone, Copy)]
struct LastUsed {
    shape: RwSignal<DrawnShape>,
    arrow: RwSignal<PathType>,
}

/// One menu of the bar: its button, and the list of its members above it
/// (`CHROME-389`, `CHROME-390`). A press on the button opens or closes the
/// list; a press on an item runs its command through `run` and closes it.
/// Escape and a press outside close it too, and the keys of every menu drive
/// it (`CHROME-026`).
///
/// Shapes and Arrows are split in two (`CHROME-291`, `TOILE-UI-558`). The
/// button shows the last one used and arms it. The arrow beside it opens the
/// list.
fn menu_button(
    menu: CreationMenu,
    active: RwSignal<Tool>,
    last: LastUsed,
    run: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let close = move || open.set(ambre_chrome::Openness::Closed);
    let root_ref = NodeRef::<html::Span>::new();
    let list_ref = NodeRef::<html::Div>::new();
    let handle = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if open.get_untracked() == ambre_chrome::Openness::Closed {
            return;
        }
        let inside = root_ref
            .get_untracked()
            .zip(ev.target())
            .and_then(|(root, target)| target.dyn_into::<web_sys::Node>().ok().map(|n| (root, n)))
            .is_some_and(|(root, node)| root.contains(Some(&node)));
        if !inside {
            open.set(ambre_chrome::Openness::Closed);
        }
    });
    on_cleanup(move || handle.remove());
    // An opened menu takes the focus, so the keys reach it (`CHROME-026`).
    Effect::new(move |_| {
        if open.get() == ambre_chrome::Openness::Open
            && let Some(list) = list_ref.get()
        {
            ambre_chrome::focus_first_item(&list);
        }
    });
    let label = ambre_commands::shown(&menu.words()).to_owned();
    let access = ambre_chrome::PageAccess::here();
    let offered = menu.members().iter().filter(|&&id| access.offers(id));
    let commands: Vec<_> = offered
        .filter_map(|&id| ambre_commands::find(registry::COMMANDS, id))
        .collect();
    // A menu left with one command shows its icon.
    let alone = match commands.as_slice() {
        [command] => command.icon.and_then(icons::resolve),
        _ => None,
    };
    // The Shapes and the Arrows buttons are split: a press arms the last one
    // used, and the arrow beside it opens the list.
    let split = matches!(menu, CreationMenu::Shapes | CreationMenu::Arrows);
    let icon = alone.unwrap_or(match menu {
        CreationMenu::Draw => icondata::LuPenTool,
        CreationMenu::Insert => icondata::LuPlus,
        CreationMenu::Shapes => icondata::LuShapes,
        CreationMenu::Arrows => icondata::LuArrowUpRight,
    });
    // The command of the shape or of the arrow a split button shows.
    let offered = Memo::new(move |_| {
        command_for_tool(if menu == CreationMenu::Arrows {
            Tool::Connector(ArrowPick::Kind(arrow_offered(
                active.get(),
                last.arrow.get(),
            )))
        } else {
            Tool::Shape(shape_offered(active.get(), last.shape.get()))
        })
    });
    // Shapes and Draw are modes: each reads pressed while one of its tools is
    // armed. Insert arms nothing, so it sets no `aria-pressed`.
    let pressed = (menu != CreationMenu::Insert).then(|| {
        Signal::derive(move || ambre_chrome::Pressed::from_bool(menu.holds(active.get())))
    });
    // The one in hand, marked in the list.
    let armed = Memo::new(move |_| split.then(|| offered.get()).flatten());
    let items = commands
        .into_iter()
        // The button of Arrows is the home of the tool its key arms.
        .filter(|command| command.id != TOOL_CONNECTOR)
        .map(|command| {
            let id = command.id;
            let chord = command.chord();
            let glyph = command.icon.and_then(icons::resolve);
            view! {
                <button
                    r#type="button"
                    role="menuitem"
                    class="ambre-menu-item"
                    data-current=move || (armed.get() == Some(id)).then_some("true")
                    data-reach=ambre_commands::Reach::Command(id).marker()
                    aria-keyshortcuts=chord.map(|c| c.to_string())
                    on:click=move |_| {
                        run.run(id);
                        close();
                    }
                >
                    {glyph.map(|g| view! { <leptos_icons::Icon icon=g /> })}
                    <span>{command.title.pick(&ambre_chrome::language()).into_string()}</span>
                    {chord.map(|c| view! { <ambre_chrome::Kbd binding=c /> })}
                </button>
            }
        })
        .collect_view();
    // The arrow of a split button: the entry opens a menu, as the mockup
    // draws Insert and Draw (`CHROME-501`).
    let arrow = || {
        view! {
            <span class="ambre-creation-arrow" aria-hidden="true">
                <leptos_icons::Icon icon=icondata::LuChevronDown />
            </span>
        }
    };
    let toggle = Callback::new(move |()| open.update(|o| *o = o.toggled()));
    let button = if split {
        view! {
            {move || offered.get().and_then(|id| ambre_commands::find(registry::COMMANDS, id)).map(|command| {
                // Arrows keeps the name and the key of its tool, whatever the kind.
                let named = (menu == CreationMenu::Arrows)
                    .then(|| ambre_commands::find(registry::COMMANDS, TOOL_CONNECTOR))
                    .flatten();
                let run_id = named.map_or(command.id, |named| named.id);
                let tip = ambre_chrome::CommandTip::of(named.unwrap_or(command));
                view! {
                    <ambre_chrome::IconButton
                        icon=command.icon.and_then(icons::resolve).unwrap_or(icon)
                        label=tip.title().as_str().to_owned()
                        chord=tip.chord()
                        description=tip.description().cloned()
                        reach=named.map(|named| ambre_commands::Reach::Command(named.id))
                        pressed=pressed
                        size=ambre_chrome::ControlSize::Large
                        look=ambre_chrome::IconLook::Ghost
                        on_press=Callback::new(move |()| run.run(run_id))
                    />
                }
            })}
            <ambre_chrome::IconButton
                icon=icondata::LuChevronDown
                label=label.clone()
                expanded=Some(open.into())
                size=ambre_chrome::ControlSize::Large
                look=ambre_chrome::IconLook::Ghost
                on_press=toggle
            />
        }
        .into_any()
    } else {
        view! {
            <ambre_chrome::IconButton
                icon=icon
                label=label.clone()
                pressed=pressed
                expanded=Some(open.into())
                size=ambre_chrome::ControlSize::Large
                look=ambre_chrome::IconLook::Ghost
                on_press=toggle
            >
                {arrow()}
            </ambre_chrome::IconButton>
        }
        .into_any()
    };
    view! {
        <span
            class="ambre-creation-menu"
            data-split=split.then_some("true")
            node_ref=root_ref
        >
            {button}
            <div
                class="ambre-creation-menu-list"
                role="menu"
                aria-label=label
                node_ref=list_ref
                hidden=move || open.get() == ambre_chrome::Openness::Closed
                on:keydown=move |ev| {
                    if let Some(list) = list_ref.get_untracked() {
                        ambre_chrome::on_menu_keydown(&ev, &list, close);
                    }
                }
            >
                {items}
            </div>
        </span>
    }
}

/// The path a creation command of the board runs: a tool arms `active`, and
/// an insert runs `on_command`. The creation bar and the Insert sheet of a
/// phone share it (`CHROME-473`).
pub fn creation_run(
    active: RwSignal<Tool>,
    on_command: Option<Callback<StaticKey<Commands>>>,
) -> Callback<StaticKey<Commands>> {
    Callback::new(move |id: StaticKey<Commands>| match tool_for_command(id) {
        Some(tool) => active.set(tool),
        None => {
            if let Some(on_command) = on_command {
                on_command.run(id);
            }
        }
    })
}

/// The board's creation bar. `active` is the shared active-tool signal, the
/// same signal the keyboard chords write and the canvas view reads. A tool
/// writes it on a press, and reads it for its pressed state. An insert runs
/// `on_command`. The bar publishes the box it covers into `cover`, which a fit
/// reads (`CHROME-170`, `ZOOM-011`).
#[component]
pub fn ToolPalette(
    active: RwSignal<Tool>,
    cover: RwSignal<ambre_client_core::cover::Cover>,
    #[prop(optional)] on_command: Option<Callback<StaticKey<Commands>>>,
) -> impl IntoView {
    let run = creation_run(active, on_command);
    let armed = Signal::derive(move || command_for_tool(active.get()));
    // A key, the palette or the picker arms one: each is the last used.
    let last = LastUsed {
        shape: RwSignal::new(DrawnShape::default()),
        arrow: RwSignal::new(PathType::default()),
    };
    Effect::new(move |_| {
        let shape = shape_offered(active.get(), last.shape.get_untracked());
        if shape != last.shape.get_untracked() {
            last.shape.set(shape);
        }
        let arrow = arrow_offered(active.get(), last.arrow.get_untracked());
        if arrow != last.arrow.get_untracked() {
            last.arrow.set(arrow);
        }
    });
    let sticky = ambre_chrome::CreationSlot {
        command: TOOL_STICKY,
        view: ViewFn::from(move || sticky_button(active)),
    };
    // A tool that writes leaves the hand of a user who lost the right to
    // write (`CHROME-699`).
    let access = ambre_chrome::PageAccess::here();
    Effect::new(move |_| {
        if command_for_tool(active.get()).is_some_and(|id| !access.offers(id)) {
            active.set(Tool::Select);
        }
    });
    // Each menu draws in the slot of the first member the page offers; its
    // other members draw nothing in the bar itself.
    let menus = CreationMenu::ALL.into_iter().flat_map(|menu| {
        menu.members()
            .iter()
            .map(move |&command| ambre_chrome::CreationSlot {
                command,
                view: ViewFn::from(move || {
                    let first = menu.members().iter().find(|&&id| access.offers(id));
                    (first == Some(&command)).then(|| menu_button(menu, active, last, run))
                }),
            })
    });
    let slots: Vec<_> = std::iter::once(sticky).chain(menus).collect();
    view! {
        <ambre_chrome::CreationBar
            table=registry::COMMANDS
            resolve=|command| command.icon.and_then(icons::resolve)
            on_command=run
            cover=cover
            armed=Some(armed)
            slots=slots
            rule_before=TOOL_PEN
        />
    }
}
