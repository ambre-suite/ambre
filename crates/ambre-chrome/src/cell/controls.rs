//! The shared cell controls: the grid of borders, the pen beside it, and the
//! two alignment bars (`CHROME-641`). Each hands its pick to the application
//! as one [`CellEdit`] (`CHROME-648`).

use ambre_commands::Reach;
use ambre_core::index::Pos;
use ambre_core::{BorderLine, BorderPen, BorderPreset, CellHAlign, CellVAlign, Rgb};
use leptos::html;
use leptos::prelude::*;
use leptos_icons::Icon;

use super::glyphs::{border_glyph, line_glyph};
use super::model::{BORDER_GRID, BORDER_LINES, CellEdit, h_align_face, preset_words, v_align_face};
use crate::popover::{PREVIEW_LIST_CLASS, close_outside, focus_on_open, list_arrow};
use crate::{
    ChoiceRow, ChoiceView, ColorPopover, ColourFace, IconButton, Openness, SegmentBar, Show,
};

/// The grid of borders: one icon button that opens the ten presets
/// (`CHROME-416`). A preset hands the pen the row shows beside it
/// (`CHROME-646`). The pen stays on the panel, so a cell can take a
/// different line on each edge, one click after another.
#[component]
pub fn BorderGrid(
    /// The line of the pen.
    #[prop(into)]
    line: Signal<BorderLine>,
    /// The colour of the pen, `None` for the grid line colour.
    #[prop(into)]
    colour: Signal<Option<Rgb>>,
    /// Where each preset goes.
    on_edit: Callback<CellEdit>,
) -> impl IntoView {
    let open = RwSignal::new(Openness::Closed);
    let root_ref = NodeRef::<html::Span>::new();
    let menu_ref = NodeRef::<html::Div>::new();
    close_outside(open, root_ref);
    focus_on_open(open, menu_ref);
    let apply = move |preset: BorderPreset| {
        on_edit.run(CellEdit::Borders {
            preset,
            pen: BorderPen {
                line: line.get_untracked(),
                colour: colour.get_untracked(),
            },
        });
        open.set(Openness::Closed);
    };
    let title = ambre_commands::tr!("Borders");
    view! {
        <span class="ambre-borders" data-cell-part="borders" node_ref=root_ref>
            // The icon button names the trigger in a tooltip, and keeps the
            // focus of the canvas on mousedown, so the selection survives.
            <IconButton
                icon=border_glyph(BorderPreset::All)
                label=title
                expanded=Some(Signal::from(open))
                class=PREVIEW_LIST_CLASS.as_str()
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            >
                {list_arrow()}
            </IconButton>
            <Show when=move || open.get() == Openness::Open fallback=|| ()>
                <div
                    class="ambre-borders-popover"
                    role="menu"
                    aria-label=title
                    node_ref=menu_ref
                    on:keydown=move |ev| {
                        if let Some(menu) = menu_ref.get_untracked() {
                            crate::on_menu_keydown(&ev, &menu, move || open.set(Openness::Closed));
                        }
                    }
                >
                    <div class="grid">
                        {BORDER_GRID
                            .iter()
                            .map(|&preset| {
                                let label = ambre_commands::shown(&preset_words(preset));
                                view! {
                                    <button
                                        r#type="button"
                                        role="menuitem"
                                        aria-label=label
                                        title=label
                                        on:click=move |_| apply(preset)
                                    >
                                        <Icon icon=border_glyph(preset) />
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                </div>
            </Show>
        </span>
    }
}

/// The list of the colour of the pen, after the grid of borders
/// (`CHROME-417`). It is the colour dropdown of the text colour: an icon over
/// a strip of the colour, then an arrow (`CHROME-641`).
#[component]
pub fn BorderColour(
    /// The colour of the pen, `None` for the grid line colour.
    #[prop(into)]
    colour: Signal<Option<Rgb>>,
    /// Where a picked colour goes.
    on_pick: Callback<Option<Rgb>>,
) -> impl IntoView {
    view! {
        <ColorPopover
            attr:data-cell-part="border-colour"
            title=ambre_commands::tr!("Border colour")
            icon=icondata::LuPen
            current=colour
            default=Signal::derive(|| Rgb::from_bits(0x60_6060))
            reset_label=ambre_commands::tr!("Automatic")
            on_pick=on_pick
            face=ColourFace::Strip
        />
    }
}

/// The classes of the button of the line list: a list among visual values
/// (`CHROME-399`).
const LINE_LIST_CLASS: ambre_core::StaticKey<ambre_core::CssClasses> =
    ambre_core::StaticKey::new("line-style-trigger ambre-preview-list");

/// The list of the line of the pen, after its colour (`CHROME-417`). Its
/// button draws the line as its icon, and each choice draws its line with a
/// check on the current one.
#[component]
pub fn BorderLineList(
    /// The line of the pen.
    #[prop(into)]
    line: Signal<BorderLine>,
    /// Where a picked line goes.
    on_pick: Callback<BorderLine>,
) -> impl IntoView {
    let open = RwSignal::new(Openness::Closed);
    let root_ref = NodeRef::<html::Span>::new();
    let menu_ref = NodeRef::<html::Div>::new();
    close_outside(open, root_ref);
    focus_on_open(open, menu_ref);
    let title = ambre_commands::tr!("Border style");
    view! {
        <span class="ambre-line-style" data-cell-part="border-line" node_ref=root_ref>
            <IconButton
                icon=Signal::derive(move || line_glyph(line.get()))
                label=title
                expanded=Some(Signal::from(open))
                class=LINE_LIST_CLASS.as_str()
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            >
                {list_arrow()}
            </IconButton>
            <Show when=move || open.get() == Openness::Open fallback=|| ()>
                <div
                    class="ambre-line-style-popover"
                    role="menu"
                    aria-label=title
                    node_ref=menu_ref
                    on:keydown=move |ev| {
                        if let Some(menu) = menu_ref.get_untracked() {
                            crate::on_menu_keydown(&ev, &menu, move || open.set(Openness::Closed));
                        }
                    }
                >
                    {BORDER_LINES
                        .iter()
                        .map(|&(choice, words)| {
                            let label = ambre_commands::shown(&words);
                            view! {
                                <button
                                    r#type="button"
                                    class="line-style-item"
                                    role="menuitem"
                                    aria-label=label
                                    on:click=move |_| {
                                        on_pick.run(choice);
                                        open.set(Openness::Closed);
                                    }
                                >
                                    <span class="check">
                                        <Show when=move || line.get() == choice fallback=|| ()>
                                            <Icon icon=icondata::LuCheck />
                                        </Show>
                                    </span>
                                    <span class=format!("line-preview {}", choice.css_word())></span>
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </Show>
        </span>
    }
}

/// The bar of the horizontal alignments the application declares, with the
/// one the cell draws with pressed.
#[component]
pub fn CellHAlignBar(
    /// The name of the bar.
    #[prop(into)]
    label: String,
    /// The alignments the application offers, in their order.
    offered: &'static [CellHAlign],
    /// The alignment the cell draws with.
    shown: Signal<CellHAlign>,
    /// Where a pick goes.
    on_edit: Callback<CellEdit>,
    /// The panel address of the bar.
    reach: Reach,
) -> impl IntoView {
    let selected = Signal::derive(move || {
        let at = shown.get();
        offered
            .iter()
            .position(|a| *a == at)
            .map(Pos::<ChoiceRow>::from_usize)
    });
    view! {
        <SegmentBar
            attr:data-cell-part="h-align"
            label=label
            choices=offered
                .iter()
                .map(|a| {
                    let (icon, words) = h_align_face(*a);
                    ChoiceView::icon(ambre_commands::shown(&words), icon)
                })
                .collect()
            selected=selected
            on_pick=Callback::new(move |p: Pos<ChoiceRow>| {
                if let Some(a) = p.to_index().and_then(|i| offered.get(i)) {
                    on_edit.run(CellEdit::HAlign(*a));
                }
            })
            reach=reach
        />
    }
}

/// The bar of the three vertical alignments, with the current one pressed.
#[component]
pub fn CellVAlignBar(
    /// The name of the bar.
    #[prop(into)]
    label: String,
    /// The alignment the cell draws with.
    shown: Signal<CellVAlign>,
    /// Where a pick goes.
    on_edit: Callback<CellEdit>,
    /// The panel address of the bar.
    reach: Reach,
) -> impl IntoView {
    const ALL: [CellVAlign; 3] = [CellVAlign::Top, CellVAlign::Middle, CellVAlign::Bottom];
    let selected = Signal::derive(move || {
        let at = shown.get();
        ALL.iter()
            .position(|a| *a == at)
            .map(Pos::<ChoiceRow>::from_usize)
    });
    view! {
        <SegmentBar
            attr:data-cell-part="v-align"
            label=label
            choices=ALL
                .iter()
                .map(|a| {
                    let (icon, words) = v_align_face(*a);
                    ChoiceView::icon(ambre_commands::shown(&words), icon)
                })
                .collect()
            selected=selected
            on_pick=Callback::new(move |p: Pos<ChoiceRow>| {
                if let Some(a) = p.to_index().and_then(|i| ALL.get(i)) {
                    on_edit.run(CellEdit::VAlign(*a));
                }
            })
            reach=reach
        />
    }
}
