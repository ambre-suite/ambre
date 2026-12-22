// ambre-trame/src/chrome/popovers/style.rs
// Formatting popovers (borders, font, number format, alignment, colour).

use super::*;
use ambre_chrome::Show;
use ambre_core::Flag as _;
use ambre_core::Rgb;

/// The icon and the tooltip of each preset of the grid of borders. The grid
/// shows the presets of `ui::panel::BORDER_GRID`, in its order
/// (`CHROME-416`). A click applies the current pen to the named edges, and
/// clear removes every edge.
fn border_button(preset: BorderPreset) -> (icondata::Icon, ambre_commands::TitleWords) {
    match preset {
        BorderPreset::All => (
            crate::chrome::icons::BORDER_ALL,
            ambre_commands::words!("All borders", "Toutes les bordures"),
        ),
        BorderPreset::Inner => (
            crate::chrome::icons::BORDER_INNER,
            ambre_commands::words!("Inner borders", "Bordures int\u{e9}rieures"),
        ),
        BorderPreset::InnerHorizontal => (
            crate::chrome::icons::BORDER_INNER_HORIZONTAL,
            ambre_commands::words!("Inner horizontal", "Int\u{e9}rieures horizontales"),
        ),
        BorderPreset::InnerVertical => (
            crate::chrome::icons::BORDER_INNER_VERTICAL,
            ambre_commands::words!("Inner vertical", "Int\u{e9}rieures verticales"),
        ),
        BorderPreset::Outline => (
            crate::chrome::icons::BORDER_OUTER,
            ambre_commands::words!("Outer borders", "Bordures ext\u{e9}rieures"),
        ),
        BorderPreset::Top => (
            crate::chrome::icons::BORDER_TOP,
            ambre_commands::words!("Top border", "Bordure sup\u{e9}rieure"),
        ),
        BorderPreset::Bottom => (
            crate::chrome::icons::BORDER_BOTTOM,
            ambre_commands::words!("Bottom border", "Bordure inf\u{e9}rieure"),
        ),
        BorderPreset::Left => (
            crate::chrome::icons::BORDER_LEFT,
            ambre_commands::words!("Left border", "Bordure gauche"),
        ),
        BorderPreset::Right => (
            crate::chrome::icons::BORDER_RIGHT,
            ambre_commands::words!("Right border", "Bordure droite"),
        ),
        BorderPreset::None => (
            crate::chrome::icons::BORDER_NONE,
            ambre_commands::words!("Clear borders", "Effacer les bordures"),
        ),
    }
}

/// The border stroke styles offered by the line-style picker (line pattern +
/// weight). Each is paired with its label. `BorderLine::css_word` names the
/// CSS modifier class that renders a visual preview of the stroke (see
/// `.line-preview.*` in `styles.css`).
const BORDER_STYLES: &[(BorderLine, ambre_commands::TitleWords)] = &[
    (BorderLine::Solid, ambre_commands::words!("Solid", "Plein")),
    (
        BorderLine::Medium,
        ambre_commands::words!("Medium", "Moyen"),
    ),
    (
        BorderLine::Thick,
        ambre_commands::words!("Thick", "\u{c9}pais"),
    ),
    (
        BorderLine::Dashed,
        ambre_commands::words!("Dashed", "Tirets"),
    ),
    (
        BorderLine::Dotted,
        ambre_commands::words!("Dotted", "Pointill\u{e9}s"),
    ),
    (
        BorderLine::Double,
        ambre_commands::words!("Double", "Double"),
    ),
];

/// Close `open` on any pointer-down outside `root`: selecting a cell hits
/// the canvas, which is outside the control, so the popover dismisses.
fn close_outside<E>(open: RwSignal<ambre_chrome::Openness>, root: NodeRef<E>)
where
    E: leptos::html::ElementType,
    E::Output: JsCast + Clone + 'static,
{
    let handle = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if open.get_untracked() == ambre_chrome::Openness::Closed {
            return;
        }
        let inside = root
            .get_untracked()
            .and_then(|r| r.dyn_into::<web_sys::Node>().ok())
            .zip(ev.target())
            .and_then(|(root, target)| target.dyn_into::<web_sys::Node>().ok().map(|n| (root, n)))
            .is_some_and(|(root, node)| root.contains(Some(&node)));
        if !inside {
            open.set(ambre_chrome::Openness::Closed);
        }
    });
    on_cleanup(move || handle.remove());
}

/// Move the focus into the menu `menu` once `open` opens it, so the
/// keyboard reaches its items (`CHROME-027`).
fn focus_on_open(open: RwSignal<ambre_chrome::Openness>, menu: NodeRef<html::Div>) {
    Effect::new(move |_| {
        if open.get() == ambre_chrome::Openness::Open
            && let Some(menu) = menu.get()
        {
            ambre_chrome::focus_first_item(&menu);
        }
    });
}

/// The classes of the button of a list among visual values: its preview of
/// the current value, then an arrow (`CHROME-399`).
const PREVIEW_LIST_CLASS: ambre_core::StaticKey<ambre_core::CssClasses> =
    ambre_core::StaticKey::new("ambre-preview-list");

/// The arrow after the preview on the button of a list among visual values
/// (`CHROME-399`). It tells a list from a button that runs at once.
fn list_arrow() -> impl IntoView {
    view! {
        <span class="ambre-preview-arrow" aria-hidden="true">
            <Icon icon=icondata::LuChevronDown />
        </span>
    }
}

/// The grid of borders (`trame-cell-styles`): one icon button that opens a
/// grid of eight presets (`CHROME-416`). A preset click applies the pen,
/// the colour and the style the row lists beside it, via
/// [`StylePatch::border`] (a [`BorderEdit`]). The per-edge model lets a cell
/// carry a different style and colour on each side, accumulated across
/// clicks.
#[component]
pub(crate) fn BordersPopover(style: StyleState, on_style: Callback<StylePatch>) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let root_ref = NodeRef::<html::Span>::new();
    let menu_ref = NodeRef::<html::Div>::new();
    close_outside(open, root_ref);
    focus_on_open(open, menu_ref);
    // Emit a border edit for `preset` using the current pen.
    let apply = move |preset: BorderPreset| {
        on_style.run(StylePatch {
            border: Some(BorderEdit {
                preset,
                pen: ambre_core::BorderPen {
                    line: style.border_line.get_untracked(),
                    colour: style.border_color.get_untracked(),
                },
            }),
            ..Default::default()
        });
        open.set(ambre_chrome::Openness::Closed);
    };
    view! {
        <span class="ambre-borders" node_ref=root_ref>
            // The icon button names the trigger in a tooltip, and keeps the
            // grid's focus on mousedown, so the active cell survives the press.
            <ambre_chrome::IconButton
                icon=crate::chrome::icons::BORDER_ALL
                label=ambre_commands::tr!("Borders", "Bordures")
                expanded=Some(Signal::from(open))
                class=PREVIEW_LIST_CLASS.as_str()
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            >
                {list_arrow()}
            </ambre_chrome::IconButton>
            <Show when=move || open.get() == ambre_chrome::Openness::Open fallback=|| ()>
                <div
                    class="ambre-borders-popover"
                    role="menu"
                    aria-label=ambre_commands::tr!("Borders", "Bordures")
                    node_ref=menu_ref
                    on:keydown=move |ev| {
                        if let Some(menu) = menu_ref.get_untracked() {
                            ambre_chrome::on_menu_keydown(&ev, &menu, move || open.set(ambre_chrome::Openness::Closed));
                        }
                    }
                >
                    <div class="grid">
                        {crate::ui::panel::BORDER_GRID
                            .iter()
                            .map(|&preset| {
                                let (icon, words) = border_button(preset);
                                let label = ambre_commands::shown(&words);
                                view! {
                                    <button
                                        role="menuitem"
                                        aria-label=label
                                        title=label
                                        on:click=move |_| apply(preset)
                                    >
                                        <Icon icon=icon />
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

/// The list of the border colour, after the grid of borders (`CHROME-417`).
/// Its button shows a dot of the colour of the pen, which the next preset
/// applies, then an arrow, as the mockup draws it.
#[component]
pub(crate) fn BorderColour(style: StyleState) -> impl IntoView {
    view! {
        <ColorPopover
            title=ambre_commands::tr!("Border colour", "Couleur de bordure")
            icon=icondata::LuPaintBucket
            current=style.border_color
            default=Signal::derive(|| Rgb::from_bits(0x60_6060))
            reset_label=ambre_commands::tr!("Automatic", "Automatique")
            on_pick=Callback::new(move |c| style.border_color.set(c))
            face=ambre_chrome::ColourFace::Dot
        />
    }
}

/// The classes of the button of the border style list: a list among visual
/// values (`CHROME-399`).
const LINE_STYLE_TRIGGER_CLASS: ambre_core::StaticKey<ambre_core::CssClasses> =
    ambre_core::StaticKey::new("line-style-trigger ambre-preview-list");

/// A stroke drawn across the box of an icon, for the button of the border
/// style list: it previews the stroke of the pen (`CHROME-417`).
macro_rules! line_glyph {
    ($name:ident, $data:literal) => {
        static $name: icondata::Icon = &icondata_core::IconData {
            style: None,
            x: None,
            y: None,
            width: Some("24"),
            height: Some("24"),
            view_box: Some("0 0 24 24"),
            stroke_linecap: Some("butt"),
            stroke_linejoin: None,
            stroke_width: Some("1.5"),
            stroke: Some("currentColor"),
            fill: Some("none"),
            data: $data,
        };
    };
}

line_glyph!(SOLID_LINE, r#"<path d="M2 12h20" />"#);
line_glyph!(
    DASHED_LINE,
    r#"<path d="M2 12h20" stroke-dasharray="4 3" />"#
);
line_glyph!(
    DOTTED_LINE,
    r#"<path d="M2 12h20" stroke-dasharray="1.5 2" />"#
);
line_glyph!(MEDIUM_LINE, r#"<path d="M2 12h20" stroke-width="2.5" />"#);
line_glyph!(THICK_LINE, r#"<path d="M2 12h20" stroke-width="4" />"#);
line_glyph!(DOUBLE_LINE, r#"<path d="M2 10.5h20 M2 13.5h20" />"#);

/// The glyph of the button of the border style list for `style`.
fn line_glyph(style: BorderLine) -> icondata::Icon {
    match style {
        BorderLine::Solid => SOLID_LINE,
        BorderLine::Dashed => DASHED_LINE,
        BorderLine::Dotted => DOTTED_LINE,
        BorderLine::Medium => MEDIUM_LINE,
        BorderLine::Thick => THICK_LINE,
        BorderLine::Double => DOUBLE_LINE,
    }
}

/// The list of the border style, after the border colour (`CHROME-417`).
/// Its button draws the stroke of the pen as its icon, and each choice draws
/// its stroke with a check on the active one.
#[component]
pub(crate) fn BorderStyleList(style: StyleState) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let root_ref = NodeRef::<html::Span>::new();
    let menu_ref = NodeRef::<html::Div>::new();
    close_outside(open, root_ref);
    focus_on_open(open, menu_ref);
    let title = ambre_commands::tr!("Border style", "Style de bordure");
    view! {
        <span class="ambre-line-style" node_ref=root_ref>
            <ambre_chrome::IconButton
                icon=Signal::derive(move || line_glyph(style.border_line.get()))
                label=title
                expanded=Some(Signal::from(open))
                class=LINE_STYLE_TRIGGER_CLASS.as_str()
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            >
                {list_arrow()}
            </ambre_chrome::IconButton>
            <Show when=move || open.get() == ambre_chrome::Openness::Open fallback=|| ()>
                <div
                    class="ambre-line-style-popover"
                    role="menu"
                    aria-label=ambre_commands::tr!("Border style", "Style de bordure")
                    node_ref=menu_ref
                    on:keydown=move |ev| {
                        if let Some(menu) = menu_ref.get_untracked() {
                            ambre_chrome::on_menu_keydown(&ev, &menu, move || open.set(ambre_chrome::Openness::Closed));
                        }
                    }
                >
                    {BORDER_STYLES
                        .iter()
                        .map(|&(bs, words)| {
                            let label = ambre_commands::shown(&words);
                            view! {
                                <button
                                    class="line-style-item"
                                    role="menuitem"
                                    aria-label=label
                                    on:click=move |_| {
                                        style.border_line.set(bs);
                                        open.set(ambre_chrome::Openness::Closed);
                                    }
                                >
                                    <span class="check">
                                        <Show
                                            when=move || style.border_line.get() == bs
                                            fallback=|| ()
                                        >
                                            <Icon icon=icondata::LuCheck />
                                        </Show>
                                    </span>
                                    <span class=format!("line-preview {}", bs.css_word())></span>
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </Show>
        </span>
    }
}

/// The icon and the name of each choice of the wrap list
/// (`ui::panel::WRAPS`).
fn wrap_face(wrap: ambre_core::Wrapping) -> (icondata::Icon, ambre_commands::TitleWords) {
    match wrap {
        ambre_core::Wrapping::Overflow => (
            crate::chrome::icons::WRAP_OVERFLOW,
            ambre_commands::words!("Overflow", "D\u{e9}border"),
        ),
        ambre_core::Wrapping::Wrap => (
            crate::chrome::icons::WRAP_WRAP,
            ambre_commands::words!("Wrap", "Renvoyer \u{e0} la ligne"),
        ),
        ambre_core::Wrapping::Clip => (
            crate::chrome::icons::WRAP_CLIP,
            ambre_commands::words!("Clip", "Rogner"),
        ),
    }
}

/// The list of the text wrapping of the cells (`CHROME-399`). The choices
/// are visual, so its button previews the current choice, then an arrow.
/// Each row draws its own icon, then its name, with the current one checked.
#[component]
pub(crate) fn WrapList(style: StyleState, on_style: Callback<StylePatch>) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let root_ref = NodeRef::<html::Span>::new();
    let menu_ref = NodeRef::<html::Div>::new();
    close_outside(open, root_ref);
    focus_on_open(open, menu_ref);
    let title = ambre_commands::tr!("Text wrapping", "Renvoi \u{e0} la ligne");
    view! {
        <span class="ambre-wrap" node_ref=root_ref>
            <ambre_chrome::IconButton
                icon=Signal::derive(move || wrap_face(style.wrap.get()).0)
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
                        .map(|&wrap| {
                            let (icon, words) = wrap_face(wrap);
                            let name = ambre_commands::shown(&words);
                            view! {
                                <button
                                    class="ambre-split-item"
                                    role="menuitemradio"
                                    aria-checked=move || ambre_chrome::Checked::from_bool(style.wrap.get() == wrap).aria()
                                    on:mousedown=move |ev| ev.prevent_default()
                                    on:click=move |_| {
                                        open.set(ambre_chrome::Openness::Closed);
                                        on_style.run(StylePatch { wrap: Some(wrap), ..Default::default() });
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
    (
        CellFormat::General,
        ambre_commands::words!("General", "Standard"),
    ),
    (
        CellFormat::Number,
        ambre_commands::words!("Number", "Nombre"),
    ),
    // The list adds the symbol of the workbook's currency after this name
    // (`CHROME-381`).
    (
        CellFormat::Currency,
        ambre_commands::words!("Currency", "Mon\u{e9}taire"),
    ),
    (
        CellFormat::Percent,
        ambre_commands::words!("Percent", "Pourcentage"),
    ),
    (
        CellFormat::Scientific,
        ambre_commands::words!("Scientific", "Scientifique"),
    ),
    (
        CellFormat::Fraction,
        ambre_commands::words!("Fraction", "Fraction"),
    ),
    (CellFormat::Date, ambre_commands::words!("Date", "Date")),
    (CellFormat::Time, ambre_commands::words!("Time", "Heure")),
    (CellFormat::Text, ambre_commands::words!("Text", "Texte")),
];

/// The horizontal alignments offered by the popover, each with its icon and
/// tooltip. The trigger mirrors the active entry's icon.
pub(crate) const H_ALIGNS: &[(CellHAlign, icondata::Icon, ambre_commands::TitleWords)] = &[
    (
        CellHAlign::Left,
        icondata::LuAlignLeft,
        ambre_commands::words!("Align left", "Aligner \u{e0} gauche"),
    ),
    (
        CellHAlign::Centre,
        icondata::LuAlignCenter,
        ambre_commands::words!("Align center", "Centrer"),
    ),
    (
        CellHAlign::Right,
        icondata::LuAlignRight,
        ambre_commands::words!("Align right", "Aligner \u{e0} droite"),
    ),
];

/// The vertical alignments offered by the popover, each with its icon and
/// tooltip. The trigger mirrors the active entry's icon.
pub(crate) const V_ALIGNS: &[(CellVAlign, icondata::Icon, ambre_commands::TitleWords)] = &[
    (
        CellVAlign::Top,
        icondata::LuAlignVerticalJustifyStart,
        ambre_commands::words!("Align top", "Aligner en haut"),
    ),
    (
        CellVAlign::Middle,
        icondata::LuAlignVerticalJustifyCenter,
        ambre_commands::words!("Align middle", "Centrer verticalement"),
    ),
    (
        CellVAlign::Bottom,
        icondata::LuAlignVerticalJustifyEnd,
        ambre_commands::words!("Align bottom", "Aligner en bas"),
    ),
];

// The colour popover itself now lives in `ambre-chrome` (`ambre_chrome::ColorPopover`),
// re-exported through `super` so the call sites here and in `bars.rs` are unchanged.
// Trame uses it in RGB mode (no `alpha` prop); Toile's inspector uses the same
// component with `alpha=true` (`toile-styles`).
