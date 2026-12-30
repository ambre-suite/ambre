//! The fill, the merge split button and the groups of the rows and columns
//! section, as both applications share them (`CHROME-651`, `CHROME-643`).
//!
//! Each takes the commands of its application from that application's
//! registry, so a tooltip reads the title and the shortcut it declares. None
//! names an application (`CHROME-635`).

use ambre_commands::{Command, Property, Reach, Reading, TitleWords};
use ambre_core::{Commands, Rgb, StaticKey};
use leptos::prelude::*;

use super::model::{CellEdit, MergeGesture};
use crate::{
    ActionButton, ActionFace, ActionGroup, Availability, ColourFace, ColourField, CommandTip,
    IconButton, IconOf, Openness, Show,
};

/// The fill of the cells: the colour dropdown of the text colour, as a strip
/// under the bucket (`CHROME-323`, `CHROME-641`). A pick hands
/// [`CellEdit::Fill`].
#[component]
pub fn CellFill(
    property: &'static Property,
    #[prop(into)] value: Signal<Reading<Option<Rgb>>>,
    #[prop(into)] default: Signal<Rgb>,
    reset_label: &'static str,
    on_edit: Callback<CellEdit>,
) -> impl IntoView {
    view! {
        <ColourField
            attr:data-cell-part="fill"
            property=property
            icon=icondata::LuPaintBucket
            value=value
            default=default
            reset_label=reset_label
            on_write=Callback::new(move |fill: Option<Rgb>| on_edit.run(CellEdit::Fill(fill)))
            face=ColourFace::Strip
        />
    }
}

/// The merge: a split button of its icon (`CHROME-324`, `CHROME-413`). A
/// press on the icon hands [`MergeGesture::Merge`]. The arrow opens
/// `options`, in text with their icons (`CHROME-419`), and moves the focus
/// into them (`CHROME-027`). Each option hands its gesture, so the
/// application turns one neutral edit into one command (`CHROME-648`). The
/// commands give the faces alone. `availability` turns the icon off, as the
/// reason the page gives for `main` does (`CHROME-727`), and `arrow` the
/// arrow (`CHROME-478`).
#[component]
pub fn MergeSplit(
    main: &'static Command,
    options: Vec<(&'static Command, MergeGesture)>,
    icon_of: IconOf,
    #[prop(into)] availability: Signal<Availability>,
    #[prop(into)] arrow: Signal<Availability>,
    on_edit: Callback<CellEdit>,
) -> impl IntoView {
    let open = RwSignal::new(Openness::Closed);
    let menu_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if open.get() == Openness::Open
            && let Some(menu) = menu_ref.get()
        {
            crate::focus_first_item(&menu);
        }
    });
    let access = crate::PageAccess::here();
    let options_label = ambre_commands::tr!("Merge options");
    let items = move || {
        options
            .iter()
            .map(|&(command, gesture)| {
                let name = CommandTip::of(command).title().as_str().to_owned();
                let why = move || access.why_off(command.id);
                view! {
                    <button
                        r#type="button"
                        class="ambre-split-item"
                        role="menuitem"
                        data-reach=Reach::Command(command.id).marker()
                        disabled=move || why().is_some()
                        title=move || why().map(|why| ambre_commands::shown(&why))
                        on:click=move |_| {
                            open.set(Openness::Closed);
                            on_edit.run(CellEdit::Merge(gesture));
                        }
                    >
                        {icon_of(command).map(|i| view! { <leptos_icons::Icon icon=i /> })}
                        <span>{name}</span>
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <span
            class="ambre-kit-control ambre-split"
            data-cell-part="merge"
            data-reach=Reach::Command(main.id).marker()
        >
            <IconButton
                icon=icon_of(main).unwrap_or(icondata::LuTableCellsMerge)
                tip=Signal::derive(move || CommandTip::of(main).off(access.why_off(main.id)))
                availability=Signal::derive(move || match access.why_off(main.id) {
                    Some(_) => Availability::Disabled,
                    None => availability.get(),
                })
                on_press=Callback::new(move |()| on_edit.run(CellEdit::Merge(MergeGesture::Merge)))
            />
            <IconButton
                icon=icondata::LuChevronDown
                label=options_label
                expanded=Some(Signal::from(open))
                availability=arrow
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            />
            <Show when=move || open.get() == Openness::Open fallback=|| ()>
                <div
                    class="ambre-split-menu"
                    role="menu"
                    aria-label=options_label
                    node_ref=menu_ref
                    on:keydown=move |ev| {
                        if let Some(menu) = menu_ref.get_untracked() {
                            crate::on_menu_keydown(&ev, &menu, move || open.set(Openness::Closed));
                        }
                    }
                >
                    {items.clone()}
                </div>
            </Show>
        </span>
    }
}

/// The shared cell controls under `root`, in the order they are drawn, each
/// by the name of its part. The parts are `fill`, `borders`,
/// `border-colour`, `border-line`, `h-align`, `v-align`, `merge` and
/// `line-group`. The tests of both applications read their sections
/// through it (`CHROME-651`, `CHROME-643`).
#[must_use]
pub fn cell_parts(root: &web_sys::Element) -> Vec<String> {
    let Ok(found) = root.query_selector_all("[data-cell-part]") else {
        return Vec::new();
    };
    (0..found.length())
        .filter_map(|i| found.item(i))
        .filter_map(|node| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(node).ok())
        .filter_map(|element| element.get_attribute("data-cell-part"))
        .collect()
}

/// The trash of a lone delete of the panel, whatever glyph the command
/// draws in the bar and the menu (`CHROME-572`).
fn trash_of(_: &Command) -> Option<icondata::Icon> {
    Some(icondata::LuTrash)
}

/// One group of the rows and columns section: its caption above its
/// buttons (`CHROME-420`). Each insert is a text action that leads with the
/// icon of its command and reads its direction (`CHROME-401`, `CHROME-404`).
/// The delete shows its trash alone, and its tooltip names the axis
/// (`CHROME-402`, `CHROME-422`, `CHROME-572`).
#[component]
pub fn LineGroup(
    caption: TitleWords,
    inserts: [(&'static Command, TitleWords); 2],
    delete: &'static Command,
    icon_of: IconOf,
    on_command: Callback<StaticKey<Commands>>,
    #[prop(optional_no_strip)] counted: Option<crate::CountedTitleOf>,
) -> impl IntoView {
    let inserts = inserts
        .into_iter()
        .map(|(command, words)| {
            view! {
                <ActionButton command=command icon_of=icon_of on_command=on_command label=Some(words) counted=counted />
            }
        })
        .collect_view();
    view! {
        <ActionGroup attr:data-cell-part="line-group" caption=caption>
            {inserts}
            <ActionButton command=delete icon_of=trash_of on_command=on_command face=ActionFace::Icon />
        </ActionGroup>
    }
}
