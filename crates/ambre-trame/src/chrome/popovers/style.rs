// ambre-trame/src/chrome/popovers/style.rs
// Formatting popovers (borders, font, number format, alignment, colour).

use super::*;
use ambre_chrome::Show;
use ambre_chrome::{PREVIEW_LIST_CLASS, close_outside, focus_on_open, list_arrow};
use ambre_core::Flag as _;

/// The icon and the name of each choice of the wrap list
/// (`ui::panel::WRAPS`).
fn wrap_face(wrap: ambre_core::Wrapping) -> (icondata::Icon, ambre_commands::TitleWords) {
    match wrap {
        ambre_core::Wrapping::Overflow => (
            crate::chrome::icons::WRAP_OVERFLOW,
            ambre_commands::words!("Overflow"),
        ),
        ambre_core::Wrapping::Wrap => (
            crate::chrome::icons::WRAP_WRAP,
            ambre_commands::words!("Wrap"),
        ),
        ambre_core::Wrapping::Clip => (
            crate::chrome::icons::WRAP_CLIP,
            ambre_commands::words!("Clip"),
        ),
    }
}

/// The list of the text wrapping of the cells (`CHROME-399`). The choices
/// are visual, so its button previews the current choice, then an arrow.
/// Each row draws its own icon, then its name, with the current one checked.
#[component]
pub(crate) fn WrapList(
    /// The wrapping the cells draw with.
    #[prop(into)]
    wrap: Signal<ambre_core::Wrapping>,
    /// Where a picked wrapping goes.
    on_pick: Callback<ambre_core::Wrapping>,
) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let root_ref = NodeRef::<html::Span>::new();
    let menu_ref = NodeRef::<html::Div>::new();
    close_outside(open, root_ref);
    focus_on_open(open, menu_ref);
    let title = ambre_commands::tr!("Text wrapping");
    view! {
        <span class="ambre-wrap" node_ref=root_ref>
            <ambre_chrome::IconButton
                icon=Signal::derive(move || wrap_face(wrap.get()).0)
                label=title
                expanded=Some(Signal::from(open))
                class=PREVIEW_LIST_CLASS.as_str()
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            >
                {list_arrow()}
            </ambre_chrome::IconButton>
            <Show when=move || open.get() == ambre_chrome::Openness::Open fallback=|| ()>
                <div
                    class="ambre-split-menu"
                    role="menu"
                    aria-label=title
                    node_ref=menu_ref
                    on:keydown=move |ev| {
                        if let Some(menu) = menu_ref.get_untracked() {
                            ambre_chrome::on_menu_keydown(&ev, &menu, move || open.set(ambre_chrome::Openness::Closed));
                        }
                    }
                >
                    {crate::ui::panel::WRAPS
                        .iter()
                        .map(|&choice| {
                            let (icon, words) = wrap_face(choice);
                            let name = ambre_commands::shown(&words);
                            view! {
                                <button
                                    r#type="button"
                                    class="ambre-split-item"
                                    role="menuitemradio"
                                    aria-checked=move || ambre_chrome::Checked::from_bool(wrap.get() == choice).aria()
                                    on:mousedown=move |ev| ev.prevent_default()
                                    on:click=move |_| {
                                        open.set(ambre_chrome::Openness::Closed);
                                        on_pick.run(choice);
                                    }
                                >
                                    <Icon icon=icon />
                                    <span>{name}</span>
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </Show>
        </span>
    }
}

/// The face a cell that names no family draws in: the base face the canvas
/// registers first (`ambre_canvas::fonts`).
const BASE_FACE: &str = "Noto Sans";

/// The composed font control: a thin adapter over the shared
/// [`ambre_chrome::FontPicker`] (the control now lives in `ambre-chrome` so Trame
/// cells and Toile elements share it). It maps the picker's family pick onto a
/// [`StylePatch`] (`None` = the "Default" reset).
#[component]
pub(crate) fn FontPopover(style: StyleState, on_style: Callback<StylePatch>) -> impl IntoView {
    let on_pick = Callback::new(move |family: Option<ambre_core::FontFamily>| {
        on_style.run(StylePatch {
            font: Some(family),
            ..Default::default()
        });
    });
    // A cell that names no family draws in the base face, so the list names
    // it (`CHROME-382`).
    view! {
        <ambre_chrome::FontPicker
            current=style.font.into()
            on_pick=on_pick
            default_label=Some(BASE_FACE)
        />
    }
}

/// The number-format families offered by the format popover, paired with their
/// labels. Clicking an item applies its [`CellFormat`] through [`StylePatch`].
pub(crate) const NUMBER_FORMATS: &[(CellFormat, ambre_commands::TitleWords)] = &[
    (CellFormat::General, ambre_commands::words!("General")),
    (CellFormat::Number, ambre_commands::words!("Number")),
    // The list adds the symbol of the workbook's currency after this name
    // (`CHROME-381`).
    (CellFormat::Currency, ambre_commands::words!("Currency")),
    (CellFormat::Percent, ambre_commands::words!("Percent")),
    (CellFormat::Scientific, ambre_commands::words!("Scientific")),
    (CellFormat::Fraction, ambre_commands::words!("Fraction")),
    (CellFormat::Date, ambre_commands::words!("Date")),
    (CellFormat::Time, ambre_commands::words!("Time")),
    (CellFormat::Text, ambre_commands::words!("Text")),
];

// The colour popover itself now lives in `ambre-chrome` (`ambre_chrome::ColorPopover`),
// re-exported through `super` so the call sites here and in `bars.rs` are unchanged.
// Trame uses it in RGB mode (no `alpha` prop); Toile's inspector uses the same
// component with `alpha=true` (`toile-styles`).
