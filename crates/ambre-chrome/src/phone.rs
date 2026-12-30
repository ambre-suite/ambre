// ambre-chrome/src/phone.rs
// ============================================================================
// The phone surfaces of Prose, Trame and Toile (`ambre-spec-shell.md`
// section 2, the phone sheets). With nothing in focus, the content shows
// with an insert button and a pinch chip, and the insert button opens the
// Insert sheet. A selection raises the quick sheet, whose Show all opens the
// sheet of the context panel.
//
// Each surface is laid out at every width. The stylesheet shows it under the
// phone width alone, so a desktop keeps the creation bar and the context bar.
// ============================================================================

use ambre_commands::{Command, Reach, TitleWords};
use ambre_core::Flag as _;
use ambre_core::{Commands, Scale, ScalesTo, StaticKey, View};
use leptos::prelude::*;

use crate::{For, PanelContent, PhoneSheet, Selection};

/// One button of the quick sheet: what it reaches, its name and its glyph.
#[derive(Clone, Copy)]
pub struct QuickEntry {
    /// The command the button runs, or the property the panel edits.
    pub reach: Reach,
    /// The name the button shows under its glyph.
    pub title: TitleWords,
    /// The glyph, which the application resolves from its own map.
    pub icon: Option<icondata::Icon>,
}

/// The grab bar on top of a phone sheet (`CHROME-476`).
fn grab(on_press: Option<Callback<()>>) -> impl IntoView {
    view! {
        <div
            class="ambre-sheet-grab"
            aria-hidden="true"
            on:click=move |_| {
                if let Some(press) = on_press {
                    press.run(());
                }
            }
        ></div>
    }
}

/// The scrim under a phone sheet, which shows while `open` reads open. A
/// press runs `close` (`CHROME-476`).
fn scrim(open: Signal<crate::Openness>, close: Callback<()>) -> impl IntoView {
    view! {
        <div
            class="ambre-sheet-scrim"
            data-open=move || open.get().aria()
            on:click=move |_| close.run(())
        ></div>
    }
}

/// The scrim under the sheet of the context panel. A press closes the sheet.
pub(crate) fn panel_scrim(sheet: RwSignal<PhoneSheet>) -> impl IntoView {
    scrim(
        Signal::derive(move || crate::Openness::from_bool(sheet.get() != PhoneSheet::Closed)),
        Callback::new(move |()| sheet.set(PhoneSheet::Closed)),
    )
}

/// Take the focus off the element that holds it outside `panel`, when the
/// window of `panel` is a phone. An editable element that holds the focus
/// keeps the system keyboard up, so the blur hides the keyboard and the sheet
/// takes its place (`CHROME-212`). A wider window keeps its focus: its panel
/// docks beside the content and covers no keyboard.
///
/// The phone is read off the grab bar of the panel, which the shell
/// stylesheet shows below the phone width alone. The threshold stays written
/// once, in the stylesheet (`CHROME-056`).
pub(crate) fn hide_keyboard_beside(panel: &web_sys::Element) {
    use wasm_bindgen::JsCast;
    let Some(document) = panel.owner_document() else {
        return;
    };
    let phone = panel
        .query_selector(".ambre-sheet-grab")
        .ok()
        .flatten()
        .zip(document.default_view())
        .and_then(|(bar, view)| view.get_computed_style(&bar).ok().flatten())
        .and_then(|style| style.get_property_value("display").ok())
        .is_some_and(|display| display != "none");
    if !phone {
        return;
    }
    let Some(focused) = document.active_element() else {
        return;
    };
    if panel.contains(Some(&focused)) {
        return;
    }
    // The cast is unchecked: an element of another realm (a frame) fails an
    // `instanceof` check, and every focusable element, HTML or SVG, has
    // `blur`.
    let _ = focused.unchecked_ref::<web_sys::HtmlElement>().blur();
}

/// The grab bar of the sheet of the context panel, which a phone alone shows.
pub(crate) fn panel_grab() -> impl IntoView {
    grab(None)
}

/// The insert button, the pinch chip and the Insert sheet of a phone
/// (`CHROME-471` to `CHROME-473`). The button and the chip show while
/// `focus` holds nothing and no sheet shows. The sheet holds one tile per
/// command `table` homes in the creation bar, in its order. A tile runs its
/// command through `run` and closes the sheet.
#[component]
pub fn PhoneInsert(
    /// What the page holds in focus: a selection, or a caret in Prose.
    focus: Signal<Selection>,
    /// The sheet of the context panel, before which the button gives way.
    panel: RwSignal<PhoneSheet>,
    /// The whole table of the booted application.
    table: &'static [Command],
    /// The glyph of a command.
    resolve: fn(&Command) -> Option<icondata::Icon>,
    /// The path a tile runs its command through.
    run: Callback<StaticKey<Commands>>,
    /// The content of the pinch chip. A page handed none shows no chip, as
    /// Trame shows its zoom in the strip of its sheet tabs.
    #[prop(optional_no_strip)]
    pinch: Option<ViewFn>,
) -> impl IntoView {
    let sheet = RwSignal::new(crate::Openness::Closed);
    let hidden = move || {
        (focus.get() == Selection::Held
            || panel.get() != PhoneSheet::Closed
            || sheet.get() == crate::Openness::Open)
            .then_some("none")
    };
    let close = Callback::new(move |()| sheet.set(crate::Openness::Closed));
    let access = crate::PageAccess::here();
    let entries = crate::creation_entries(table);
    // A page that offers nothing to insert shows no button (`CHROME-696`).
    let any = {
        let entries = entries.clone();
        Memo::new(move |_| entries.iter().any(|command| access.offers(command.id)))
    };
    let tiles = move || {
        entries
            .iter()
            .filter(|command| access.offers(command.id))
            .map(|&command| {
                let id = command.id;
                view! {
                    <button
                        r#type="button"
                        class="ambre-insert-tile"
                        data-reach=Reach::Command(id).marker()
                        on:click=move |_| {
                            close.run(());
                            run.run(id);
                        }
                    >
                        {resolve(command).map(|icon| view! { <leptos_icons::Icon icon=icon /> })}
                        <span>{command.title.pick(&crate::language()).into_string()}</span>
                    </button>
                }
            })
            .collect_view()
    };
    let title = ambre_commands::tr!("Insert");
    view! {
        {move || any.get().then(|| view! { <crate::IconButton
            icon=icondata::LuPlus
            label=title
            class="ambre-fab"
            look=crate::IconLook::Ghost
            on_press=Callback::new(move |()| sheet.set(crate::Openness::Open))
            {..}
            style:display=hidden
        /> })}
        {pinch.map(|pinch| view! { <span class="ambre-pinch" style:display=hidden>{pinch.run()}</span> })}
        {scrim(sheet.into(), close)}
        <section
            class="ambre-phone-sheet ambre-insert-sheet"
            aria-label=title
            data-open=move || sheet.get().aria()
        >
            {grab(None)}
            <header class="ambre-phone-sheet-head">
                <h2 class="ambre-phone-sheet-title">{title}</h2>
                <crate::IconButton
                    icon=icondata::LuX
                    label=ambre_commands::tr!("Close")
                    class="ambre-phone-sheet-close"
                    look=crate::IconLook::Ghost
                    on_press=close
                />
            </header>
            <div class="ambre-insert-grid">{tiles}</div>
        </section>
    }
}

/// The words of the pinch chip: the zoom, then the gesture that sets it
/// (`CHROME-472`).
#[component]
pub fn PinchZoom<S: ScalesTo<View>>(zoom: RwSignal<Scale<S, View>>) -> impl IntoView {
    move || {
        let whole = format!("{:.0}", zoom.get().get() * 100.0);
        ambre_commands::trf!("{}% \u{b7} pinch to zoom", whole)
    }
}

/// The quick sheet of a selection on a phone (`CHROME-474`, `CHROME-475`).
/// It shows while `focus` holds a selection and the sheet of the panel is
/// closed. Its head names the selection as the panel does. Show all, the
/// grab bar and an entry that reaches a property open the sheet of the panel,
/// where the property has its control. An entry that reaches a command runs
/// it through `on_command`.
#[component]
pub fn QuickSheet(
    /// Whether the page holds a selection.
    focus: Signal<Selection>,
    /// The sheet of the context panel.
    panel: RwSignal<PhoneSheet>,
    /// The title and the count of the selection, as the panel names it.
    content: PanelContent,
    /// The entries of the context bar, in its order.
    #[prop(into)]
    entries: Signal<Vec<QuickEntry>>,
    /// The one command path of the shell.
    on_command: Callback<StaticKey<Commands>>,
    /// What the application shows above the entries, such as the emoji a user
    /// reacts with.
    #[prop(optional_no_strip)]
    head: Option<ViewFn>,
) -> impl IntoView {
    let show_all = Callback::new(move |()| panel.set(PhoneSheet::Selection));
    let hidden = move || {
        (focus.get() == Selection::Empty || panel.get() != PhoneSheet::Closed).then_some("none")
    };
    view! {
        <section
            class="ambre-phone-sheet ambre-quick-sheet"
            aria-label=ambre_commands::tr!("Selection")
            style:display=hidden
        >
            {grab(Some(show_all))}
            <header class="ambre-phone-sheet-head">
                <h2 class="ambre-phone-sheet-title">
                    {move || content.title.get()}
                    <span class="ambre-phone-sheet-count">{move || content.subtitle.get()}</span>
                </h2>
                <crate::IconButton
                    icon=icondata::LuChevronDown
                    label=ambre_commands::tr!("Show all")
                    class="ambre-quick-all"
                    look=crate::IconLook::Ghost
                    on_press=show_all
                />
            </header>
            {head.map(|head| head.run())}
            <div class="ambre-quick-row">
                <For
                    each=move || entries.get()
                    key=|entry| entry.reach
                    children=move |entry| {
                        let press = move |_| match entry.reach {
                            Reach::Command(id) => on_command.run(id),
                            Reach::Property(_) => show_all.run(()),
                        };
                        view! {
                            <button r#type="button" class="ambre-quick-entry" data-reach=entry.reach.marker() on:click=press>
                                {entry.icon.map(|icon| view! { <leptos_icons::Icon icon=icon /> })}
                                <span>{entry.title.pick(&crate::language()).into_string()}</span>
                            </button>
                        }
                    }
                />
            </div>
        </section>
    }
}
