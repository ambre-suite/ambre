// ambre-chrome/src/header.rs
// ============================================================================
// The pieces of the shared header (`ambre-spec-shell.md` section 2). They
// are the field that opens the command palette, the button of a menu, and
// the primary button of the header.
//
// The header holds no command of its own. The search field runs the palette
// command of the booted application, so its chord agrees with the palette.
// A menu lists what the shell hands it.
// ============================================================================

use crate::Show;
use ambre_commands::{Command, Reach};
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;

ambre_core::define_flag! {
    /// Whether the document holds a selection, as the header of a phone reads
    /// it: the properties of the document show while it holds none
    /// (`CHROME-268`).
    pub enum Selection {
        /// Nothing is selected.
        Empty,
        /// A selection is held.
        Held,
    }
}

/// The undo and the redo of the booted application: the two commands, and
/// whether the history holds a step for each (`UNDO-006`).
#[derive(Clone, Copy)]
pub struct HistoryReach {
    /// The undo command of the table.
    pub undo: &'static Command,
    /// The redo command of the table.
    pub redo: &'static Command,
    /// Whether there is a step to undo.
    pub can_undo: Signal<crate::Availability>,
    /// Whether there is a step to redo.
    pub can_redo: Signal<crate::Availability>,
}

/// Undo and Redo in the header of a phone, which has no chord for them
/// (`CHROME-713`). They stay in place with nothing to take back, disabled. The
/// stylesheet shows them under the phone width alone.
///
/// A press keeps the focus where it is, so the keyboard stays up. A disabled
/// button takes no event, so the group prevents the default for both.
#[component]
pub fn HistoryButtons(
    history: HistoryReach,
    /// The one command path of the shell.
    on_command: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    let button = move |command: &'static Command, icon, availability| {
        view! {
            <crate::IconButton
                icon=icon
                tip=Signal::stored(crate::CommandTip::of(command))
                availability=availability
                look=crate::IconLook::Ghost
                on_press=Callback::new(move |()| on_command.run(command.id))
            />
        }
    };
    view! {
        <crate::WriterOnly>
            <span class="ambre-header-history" on:mousedown=move |ev| ev.prevent_default()>
                {button(history.undo, icondata::LuUndo2, history.can_undo)}
                {button(history.redo, icondata::LuRedo2, history.can_redo)}
            </span>
        </crate::WriterOnly>
    }
}

/// The words the search field shows, and its accessible name.
pub const SEARCH_LABEL: ambre_commands::TitleWords = ambre_commands::words!("Search for a command");

/// The field in the centre of the header that opens the command palette
/// (`CHROME-239`). It is no search engine of its own. A press runs
/// `command`, the palette command of the booted application. It runs it
/// through `on_command`, the path every trigger shares. Below the tablet
/// width the stylesheet keeps its icon alone.
#[component]
pub fn CommandSearch(
    /// The palette command of the booted application.
    command: &'static Command,
    /// The one command path of the shell.
    on_command: Callback<StaticKey<Commands>>,
    /// The words of an application whose palette goes to more than commands, in place of
    /// [`SEARCH_LABEL`].
    #[prop(optional_no_strip)]
    label: Option<&'static str>,
) -> impl IntoView {
    let id = command.id;
    let label = label.unwrap_or_else(|| ambre_commands::shown(&SEARCH_LABEL));
    view! {
        <button
            r#type="button"
            class="ambre-command-search"
            aria-label=label
            aria-haspopup="dialog"
            aria-keyshortcuts=command.chord().map(|c| c.to_string())
            data-reach=Reach::Command(id).marker()
            on:click=move |_| on_command.run(id)
        >
            <leptos_icons::Icon icon=icondata::LuSearch />
            <span class="ambre-command-search-label">{label}</span>
            {command.chord().map(|binding| view! { <crate::Kbd binding=binding /> })}
        </button>
    }
}

/// The event that asks the Ambre menu to open on its Export submenu.
const EXPORT_EVENT: &str = "ambre-show-export";

thread_local! {
    /// Whether a request for the Export submenu waits for the menu to draw
    /// its rows.
    static EXPORT_ASKED: std::cell::Cell<MenuRequest> = const { std::cell::Cell::new(MenuRequest::None) };
}

/// Open the Ambre menu on its Export submenu. The Export... row of the
/// palette of Prose calls it (`CHROME-629`).
pub fn show_export() {
    EXPORT_ASKED.with(|asked| asked.set(MenuRequest::Export));
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Ok(event) = web_sys::Event::new(EXPORT_EVENT) {
        let _ = window.dispatch_event(&event);
    }
}

/// The request that waits for the rows of the Ambre menu, which this read
/// consumes: `Export` once the palette asked for the Export submenu. The
/// rows read it as they draw.
#[must_use]
pub fn take_export_request() -> MenuRequest {
    EXPORT_ASKED.with(|asked| asked.replace(MenuRequest::None))
}

/// The request a header menu answers besides a press on its button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuRequest {
    /// A press on the button alone opens the menu.
    #[default]
    None,
    /// A request for the Export submenu opens the menu too: the Ambre menu
    /// of a document.
    Export,
}

/// The button of a header menu, and the menu it opens under it
/// (`ambre-spec-shell.md` section 2). The Ambre menu opens on the mark, the
/// avatar menu on the avatar. `trigger` draws the button, and `children` the
/// items, each a `role="menuitem"` element. A press on an item closes the menu, and so do
/// Escape and a press outside it. The keys of every menu drive it
/// (`CHROME-026`).
#[component]
pub fn HeaderMenu(
    /// The accessible name of the button.
    #[prop(into)]
    label: String,
    /// The class the button and the menu are styled by.
    class: StaticKey<ambre_core::CssClasses>,
    /// The content of the button.
    #[prop(into)]
    trigger: ViewFn,
    /// The items of the menu.
    children: ChildrenFn,
    /// The request that opens the menu besides its button.
    #[prop(optional)]
    request: MenuRequest,
) -> impl IntoView {
    let open = RwSignal::new(crate::Openness::Closed);
    let root_ref = NodeRef::<leptos::html::Div>::new();
    if request == MenuRequest::Export {
        // Only a menu the page shows answers: a menu out of the document
        // stays shut, so the request opens one menu alone.
        let asked = window_event_listener_untyped(EXPORT_EVENT, move |_| {
            if root_ref
                .get_untracked()
                .is_some_and(|root| root.is_connected())
            {
                open.set(crate::Openness::Open);
            }
        });
        on_cleanup(move || asked.remove());
    }
    let menu_ref = NodeRef::<leptos::html::Div>::new();
    // An opened menu takes the focus, so the keys reach it (`CHROME-026`).
    Effect::new(move |_| {
        if let Some(menu) = menu_ref.get() {
            crate::menu::focus_first_item(&menu);
        }
    });
    let close = move || open.set(crate::Openness::Closed);
    view! {
        <div class=format!("ambre-header-menu {}", class.as_str()) node_ref=root_ref>
            <button
                r#type="button"
                class="ambre-header-menu-button"
                aria-label=label
                aria-haspopup="menu"
                aria-expanded=move || open.get().aria()
                on:click=move |_| open.update(|o| *o = o.toggled())
            >
                {trigger.run()}
            </button>
            <Show when=move || open.get() == crate::Openness::Open>
                <div class="ambre-header-menu-backdrop" on:pointerdown=move |_| close()></div>
                <div
                    class="ambre-header-menu-list"
                    role="menu"
                    node_ref=menu_ref
                    on:click=move |_| close()
                    on:keydown=move |ev| {
                        if let Some(menu) = menu_ref.get_untracked() {
                            crate::menu::on_menu_keydown(&ev, &menu, close);
                        }
                    }
                >
                    {children()}
                </div>
            </Show>
        </div>
    }
}

/// The primary button of the header: an accent fill, an icon and a label.
/// Share is the one (`CHROME-240`).
#[component]
pub fn PrimaryButton(
    /// The icon before the label.
    icon: icondata::Icon,
    /// The words of the button.
    label: &'static str,
    /// Whether the dialog the button opens is open.
    #[prop(into)]
    expanded: Signal<crate::Openness>,
    /// Runs on a press.
    on_press: Callback<()>,
) -> impl IntoView {
    view! {
        <button
            r#type="button"
            class="ambre-primary-button"
            aria-haspopup="dialog"
            aria-expanded=move || expanded.get().aria()
            on:click=move |_| on_press.run(())
        >
            <leptos_icons::Icon icon=icon />
            <span>{label}</span>
        </button>
    }
}
