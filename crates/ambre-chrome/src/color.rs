// ambre-chrome/src/color.rs
// ============================================================================
// Shared, app-agnostic colour control: a single toolbar button toggling a
// popover. The popover combines a reset entry ("Automatic" / "No fill"), a
// curated swatch palette, and an embedded native `<input type="color">` for
// arbitrary colours. Originally Trame's cell fg/bg picker (`trame-cell-styles`);
// promoted here so Toile's style inspector (`toile-styles`) shares the very same
// control.
//
// The value is the caller's own packing, behind [`PickedColour`]: an `Rgb`
// (Trame's cells) or an `Rgba` (Toile's `ElementStyle` fill and stroke). The
// native `<input type="color">` drives the RGB channels, since the widget has no
// alpha. A packing that carries an alpha also gets an `<input type="range">`,
// which drives the alpha channel alone.
//
// Both widgets fire on every step of a drag, so each reports through its own
// `Debouncer`: a drag leaves as one pick, the last (`CHROME-015`). A swatch is
// a click and reports at once.
// ============================================================================

use crate::debounce::{DRAG_DEBOUNCE, Debouncer};

use crate::Show;
use ambre_core::{Alpha, Rgb, Rgba};
use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// The hues of the colour wheel. No theme sets them, so the wheel carries
/// them rather than the stylesheet. They go in as one property, because the
/// page policy drops a whole `style` attribute.
const WHEEL: &str = "conic-gradient(red, #ff0, lime, cyan, blue, #f0f, red)";

/// The colours a field lays out inline, before its custom-colour button
/// (`CHROME-252`). They are black, a light grey and the saturated hues of the
/// palette, in its order.
/// Each one carries its name and its CSS text as constants, so a swatch
/// formats nothing at run time.
/// One colour of an inline row: its name, its CSS value and its channels.
pub type InlineColour = (ambre_commands::TitleWords, &'static str, Rgb);

pub(crate) const INLINE: [InlineColour; 7] = [
    (
        ambre_commands::words!("Black"),
        "#000000",
        Rgb::from_bits(0x00_0000),
    ),
    (
        ambre_commands::words!("Light grey"),
        "#d9d9d9",
        Rgb::from_bits(0xd9_d9d9),
    ),
    (
        ambre_commands::words!("Red"),
        "#ff0000",
        Rgb::from_bits(0xff_0000),
    ),
    (
        ambre_commands::words!("Amber"),
        "#ffc000",
        Rgb::from_bits(0xff_c000),
    ),
    (
        ambre_commands::words!("Green"),
        "#00b050",
        Rgb::from_bits(0x00_b050),
    ),
    (
        ambre_commands::words!("Blue"),
        "#0070c0",
        Rgb::from_bits(0x00_70c0),
    ),
    (
        ambre_commands::words!("Purple"),
        "#7030a0",
        Rgb::from_bits(0x70_30a0),
    ),
];

/// What an unset colour reads as when a pick keeps its alpha: opaque black.
const UNSET: Rgba = Rgba::from_bits(0x0000_00ff);

/// Whether the picker edits the alpha channel of a packing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlphaEdit {
    /// The packing has no alpha, so the popover shows no slider.
    Absent,
    /// The popover shows an opacity slider for the alpha channel.
    Slider,
}

/// A colour packing the picker edits. The picker reads and writes the four
/// channels of an [`Rgba`], and the caller keeps its own packing.
pub trait PickedColour: Copy + Send + Sync + 'static {
    /// Whether this packing carries an alpha the picker edits.
    const ALPHA: AlphaEdit;

    /// The four channels. A packing with no alpha reads as opaque.
    fn as_rgba(self) -> Rgba;

    /// The packing of four channels. A packing with no alpha drops it.
    fn from_rgba(rgba: Rgba) -> Self;
}

impl PickedColour for Rgb {
    const ALPHA: AlphaEdit = AlphaEdit::Absent;

    fn as_rgba(self) -> Rgba {
        self.to_rgba(Alpha::OPAQUE)
    }

    fn from_rgba(rgba: Rgba) -> Self {
        rgba.rgb()
    }
}

impl PickedColour for Rgba {
    const ALPHA: AlphaEdit = AlphaEdit::Slider;

    fn as_rgba(self) -> Rgba {
        self
    }

    fn from_rgba(rgba: Rgba) -> Self {
        rgba
    }
}

/// A colour picked by its channels: the RGB, and the alpha when the pick
/// names one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pick {
    rgb: Rgb,
    /// The alpha an eight-digit spelling carries. A pick without one keeps
    /// the alpha of the colour it replaces.
    alpha: Option<Alpha>,
}

impl Pick {
    /// A pick of the RGB channels alone, as a swatch makes.
    const fn keeping_alpha(rgb: Rgb) -> Self {
        Self { rgb, alpha: None }
    }
}

/// Parse a hex colour, `"#rrggbb"` as the native widget writes it or
/// `"#rrggbbaa"` with its alpha. Any other spelling yields `None`.
fn parse_hex_color(s: &str) -> Option<Pick> {
    let hex = s
        .strip_prefix('#')
        .filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let bits = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(Pick::keeping_alpha(Rgb::from_bits(bits))),
        8 => {
            let [r, g, b, alpha] = bits.to_be_bytes();
            Some(Pick {
                rgb: Rgb::from_channels(r, g, b),
                alpha: Some(Alpha::new(alpha)),
            })
        }
        _ => None,
    }
}

/// The four channels of `picked` over `current`. The alpha is the one the
/// pick names, else the alpha of `current`, else opaque.
fn repaint_rgba(current: Option<Rgba>, picked: Pick) -> Rgba {
    let [.., kept] = current.unwrap_or(UNSET).channels();
    picked.rgb.to_rgba(picked.alpha.unwrap_or(Alpha::new(kept)))
}

/// The colour `picked` in the packing of `current`. The alpha is the one the
/// pick names, else the alpha of `current`, else opaque. A packing with no
/// alpha drops it.
#[cfg(test)]
fn repaint<C: PickedColour>(current: Option<C>, picked: Pick) -> C {
    C::from_rgba(repaint_rgba(current.map(C::as_rgba), picked))
}

/// The face of the button of a [`ColorPopover`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColourFace {
    /// The icon of the colour, as the style chips of a section draw it. The
    /// strip of the current colour under it shows outside the panel alone.
    #[default]
    Icon,
    /// A dot of the current colour, then an arrow: a list among visual
    /// values (`CHROME-399`), as the border colour and the stroke draw it.
    Dot,
    /// The icon over a strip of the current colour, then an arrow: the text
    /// colour and the highlight of a word processor.
    Strip,
}

/// The swatches a [`ColorPopover`] offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwatchSet {
    /// A palette of ten hues in tints and shades, then ten standard colours:
    /// the colour of text, a fill, a stroke.
    #[default]
    Palette,
    /// The colours of a highlighter.
    Highlight,
}

/// The ten hues of the palette, each heading its column.
const HUES: [Rgb; 10] = [
    Rgb::from_bits(0x00_0000),
    Rgb::from_bits(0xff_ffff),
    Rgb::from_bits(0x44_546a),
    Rgb::from_bits(0xe7_e6e6),
    Rgb::from_bits(0x44_72c4),
    Rgb::from_bits(0xed_7d31),
    Rgb::from_bits(0xa5_a5a5),
    Rgb::from_bits(0xff_c000),
    Rgb::from_bits(0x5b_9bd5),
    Rgb::from_bits(0x70_ad47),
];

/// The five tones of each hue, a row each, from the lightest to the darkest.
const TONES: [[Rgb; 10]; 5] = [
    [
        Rgb::from_bits(0x7f_7f7f),
        Rgb::from_bits(0xf2_f2f2),
        Rgb::from_bits(0xd6_dce4),
        Rgb::from_bits(0xd0_cece),
        Rgb::from_bits(0xd9_e2f3),
        Rgb::from_bits(0xfb_e5d5),
        Rgb::from_bits(0xed_eded),
        Rgb::from_bits(0xff_f2cc),
        Rgb::from_bits(0xde_ebf6),
        Rgb::from_bits(0xe2_efd9),
    ],
    [
        Rgb::from_bits(0x59_5959),
        Rgb::from_bits(0xd9_d9d9),
        Rgb::from_bits(0xad_b9ca),
        Rgb::from_bits(0xae_abab),
        Rgb::from_bits(0xb4_c6e7),
        Rgb::from_bits(0xf7_cbac),
        Rgb::from_bits(0xdb_dbdb),
        Rgb::from_bits(0xfe_e599),
        Rgb::from_bits(0xbd_d7ee),
        Rgb::from_bits(0xc5_e0b3),
    ],
    [
        Rgb::from_bits(0x3f_3f3f),
        Rgb::from_bits(0xbf_bfbf),
        Rgb::from_bits(0x84_96b0),
        Rgb::from_bits(0x75_7171),
        Rgb::from_bits(0x8e_aadb),
        Rgb::from_bits(0xf4_b183),
        Rgb::from_bits(0xc9_c9c9),
        Rgb::from_bits(0xff_d965),
        Rgb::from_bits(0x9c_c3e5),
        Rgb::from_bits(0xa8_d08d),
    ],
    [
        Rgb::from_bits(0x26_2626),
        Rgb::from_bits(0xa6_a6a6),
        Rgb::from_bits(0x33_3f4f),
        Rgb::from_bits(0x3a_3838),
        Rgb::from_bits(0x2f_5496),
        Rgb::from_bits(0xc5_5a11),
        Rgb::from_bits(0x7b_7b7b),
        Rgb::from_bits(0xbf_9000),
        Rgb::from_bits(0x2e_75b5),
        Rgb::from_bits(0x53_8135),
    ],
    [
        Rgb::from_bits(0x0d_0d0d),
        Rgb::from_bits(0x7f_7f7f),
        Rgb::from_bits(0x22_2a35),
        Rgb::from_bits(0x17_1616),
        Rgb::from_bits(0x1f_3864),
        Rgb::from_bits(0x83_3c0b),
        Rgb::from_bits(0x52_5252),
        Rgb::from_bits(0x7f_6000),
        Rgb::from_bits(0x1e_4e79),
        Rgb::from_bits(0x37_5623),
    ],
];

/// The ten standard colours, under the palette.
const STANDARD: [Rgb; 10] = [
    Rgb::from_bits(0xc0_0000),
    Rgb::from_bits(0xff_0000),
    Rgb::from_bits(0xff_c000),
    Rgb::from_bits(0xff_ff00),
    Rgb::from_bits(0x92_d050),
    Rgb::from_bits(0x00_b050),
    Rgb::from_bits(0x00_b0f0),
    Rgb::from_bits(0x00_70c0),
    Rgb::from_bits(0x00_2060),
    Rgb::from_bits(0x70_30a0),
];

/// The colours of a highlighter, as a word processor offers them.
const HIGHLIGHTS: [Rgb; 15] = [
    Rgb::from_bits(0xff_ff00),
    Rgb::from_bits(0x00_ff00),
    Rgb::from_bits(0x00_ffff),
    Rgb::from_bits(0xff_00ff),
    Rgb::from_bits(0x00_00ff),
    Rgb::from_bits(0xff_0000),
    Rgb::from_bits(0x00_0080),
    Rgb::from_bits(0x00_8080),
    Rgb::from_bits(0x00_8000),
    Rgb::from_bits(0x80_0080),
    Rgb::from_bits(0x80_0000),
    Rgb::from_bits(0x80_8000),
    Rgb::from_bits(0x80_8080),
    Rgb::from_bits(0xc0_c0c0),
    Rgb::from_bits(0x00_0000),
];

/// The most colours the recent row keeps.
const RECENT_ROW: usize = 10;

thread_local! {
    /// The colours picked in this tab, the latest first. They live as long
    /// as the tab and are never written anywhere.
    static RECENT: std::cell::RefCell<Vec<Rgb>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Put `rgb` first in the recent row.
fn remember(rgb: Rgb) {
    RECENT.with_borrow_mut(|recent| {
        recent.retain(|kept| *kept != rgb);
        recent.insert(0, rgb);
        recent.truncate(RECENT_ROW);
    });
}

/// A composed colour control. `on_pick` receives `Some(colour)` for a chosen
/// colour or `None` for the reset entry. A packing with an alpha also gets an
/// opacity slider (see the module header).
///
/// The packing stops at this wrapper. The popover below reads and writes
/// four channels, so the main instance carries one copy of its view.
#[component]
pub fn ColorPopover<C: PickedColour>(
    /// The accessible name. It may change while the control stays.
    #[prop(into)]
    title: Signal<String>,
    icon: icondata::Icon,
    #[prop(into)] current: Signal<Option<C>>,
    default: Signal<C>,
    reset_label: &'static str,
    on_pick: Callback<Option<C>>,
    #[prop(optional)] face: ColourFace,
    /// The colours the document already holds, offered first.
    #[prop(optional, into)]
    used: Signal<Vec<Rgba>>,
    /// The swatches the popover offers.
    #[prop(optional)]
    swatches: SwatchSet,
    /// Whether the popover shows the opacity slider. Unset, the packing
    /// decides; a caller hides it for a colour that has no opacity to set.
    #[prop(optional_no_strip)]
    alpha_edit: Option<AlphaEdit>,
) -> impl IntoView {
    color_popover(
        title,
        (icon, face, swatches),
        Signal::derive(move || current.get().map(C::as_rgba)),
        Signal::derive(move || default.get().as_rgba()),
        used,
        alpha_edit.unwrap_or(C::ALPHA),
        reset_label,
        Callback::new(move |picked: Option<Rgba>| on_pick.run(picked.map(C::from_rgba))),
    )
}

/// A row of swatches in a grid of ten columns. The colour `current` reads
/// wears the ring.
fn swatch_grid(
    class: &'static str,
    colours: Vec<Rgb>,
    current: Signal<Option<Rgba>>,
    pick: Callback<Rgb>,
) -> AnyView {
    let swatches = colours
        .into_iter()
        .map(|rgb| {
            let name = rgb.to_string();
            let on = move || {
                if current.get().is_some_and(|c| c.rgb() == rgb) {
                    "true"
                } else {
                    "false"
                }
            };
            view! {
                <button
                    r#type="button"
                    aria-label=name.clone()
                    title=name.clone()
                    aria-pressed=on
                    style:background-color=name
                    on:mousedown=move |ev| ev.prevent_default()
                    on:click=move |_| pick.run(rgb)
                ></button>
            }
        })
        .collect_view();
    view! { <div class=class>{swatches}</div> }.into_any()
}

/// Ask the browser's eyedropper for a colour on the screen, and hand it to
/// `on_pick`. A browser without one shows no button, so this does nothing.
fn eyedrop(on_pick: impl FnOnce(Rgb) + 'static) {
    use js_sys::Reflect;
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(class) = Reflect::get(&window, &"EyeDropper".into())
        .ok()
        .filter(wasm_bindgen::JsValue::is_function)
    else {
        return;
    };
    let class: js_sys::Function = class.unchecked_into();
    let Ok(dropper) = Reflect::construct(&class, &js_sys::Array::new()) else {
        return;
    };
    let Some(open) = Reflect::get(&dropper, &"open".into())
        .ok()
        .filter(wasm_bindgen::JsValue::is_function)
    else {
        return;
    };
    let open: js_sys::Function = open.unchecked_into();
    let Ok(promise) = open.call0(&dropper) else {
        return;
    };
    let done =
        wasm_bindgen::closure::Closure::once_into_js(move |result: wasm_bindgen::JsValue| {
            if let Some(pick) = Reflect::get(&result, &"sRGBHex".into())
                .ok()
                .and_then(|hex| hex.as_string())
                .and_then(|hex| parse_hex_color(&hex))
            {
                on_pick(pick.rgb);
            }
        });
    // A refusal, an Escape, rejects the promise: nothing is picked.
    let refused = wasm_bindgen::closure::Closure::once_into_js(|_: wasm_bindgen::JsValue| {});
    if let Some(then) = Reflect::get(&promise, &"then".into())
        .ok()
        .filter(wasm_bindgen::JsValue::is_function)
    {
        let then: js_sys::Function = then.unchecked_into();
        let _ = then.call2(&promise, &done, &refused);
    }
}

/// Whether the browser offers an eyedropper.
fn has_eyedropper() -> bool {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"EyeDropper".into()).ok())
        .is_some_and(|class| class.is_function())
}

/// Place the popover under its trigger, outside any scroll that would clip
/// it. Its left stands at the trigger, pulled left to stay in the window. It
/// stands above the trigger when the window has no room below.
pub fn place_popover(root: &web_sys::Element, popover: &web_sys::HtmlElement) {
    const GAP: f64 = 4.0;
    const EDGE: f64 = 8.0;
    let Some(window) = web_sys::window() else {
        return;
    };
    let width_of = |v: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| {
        v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0)
    };
    let (view_w, view_h) = (
        width_of(window.inner_width()),
        width_of(window.inner_height()),
    );
    let trigger = root.get_bounding_client_rect();
    let bounds = root
        .closest(".ambre-ctx-panel, .ambre-context-panel")
        .ok()
        .flatten()
        .map_or(view_w, |panel| panel.get_bounding_client_rect().right());
    let (w, h) = (
        f64::from(popover.offset_width()),
        f64::from(popover.offset_height()),
    );
    let left = trigger
        .left()
        .min(bounds - w - EDGE)
        .min(view_w - w - EDGE)
        .max(EDGE);
    let below = trigger.bottom() + GAP;
    let above = trigger.top() - GAP - h;
    let top = if below + h <= view_h - EDGE || above < EDGE {
        below.min(view_h - h - EDGE).max(EDGE)
    } else {
        above
    };
    // A bar that a transform moves holds its fixed descendants, so the two
    // lengths count from that bar.
    let origin = crate::controls::fixed_origin(root);
    let (left, top) = (
        left - f64::from(origin.x.get()),
        top - f64::from(origin.y.get()),
    );
    let style = popover.style();
    let _ = style.set_property("position", "fixed");
    let _ = style.set_property("left", &format!("{left}px"));
    let _ = style.set_property("top", &format!("{top}px"));
    let _ = style.set_property("right", "auto");
    let _ = style.set_property("margin-top", "0");
}

/// Place the popover under its trigger each time it opens.
pub fn place_on_open(root: NodeRef<html::Span>, popover: NodeRef<html::Div>) {
    Effect::new(move |_| {
        if let (Some(root), Some(popover)) = (root.get(), popover.get()) {
            place_popover(&root, &popover);
        }
    });
}

/// Keep a popover under its trigger: close it on a pointer-down outside
/// `root`, and place it under the trigger each time it opens.
pub fn popover_behaviour(
    open: RwSignal<crate::Openness>,
    root_ref: NodeRef<html::Span>,
    popover_ref: NodeRef<html::Div>,
) {
    let handle = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if open.get_untracked() == crate::Openness::Closed {
            return;
        }
        let inside = root_ref
            .get_untracked()
            .zip(ev.target())
            .and_then(|(root, target)| target.dyn_into::<web_sys::Node>().ok().map(|n| (root, n)))
            .is_some_and(|(root, node)| root.contains(Some(&node)));
        if !inside {
            open.set(crate::Openness::Closed);
        }
    });
    on_cleanup(move || handle.remove());
    place_on_open(root_ref, popover_ref);
}

/// The popover of [`ColorPopover`], over the four channels of an [`Rgba`].
/// A write leaves through `on_pick`, which puts it back in the caller's
/// packing.
#[expect(
    clippy::too_many_arguments,
    reason = "one view, each argument a distinct input of the picker"
)]
fn color_popover(
    title: Signal<String>,
    (icon, face, swatches): (icondata::Icon, ColourFace, SwatchSet),
    current: Signal<Option<Rgba>>,
    default: Signal<Rgba>,
    used: Signal<Vec<Rgba>>,
    alpha_edit: AlphaEdit,
    reset_label: &'static str,
    on_pick: Callback<Option<Rgba>>,
) -> AnyView {
    let open = RwSignal::new(crate::Openness::Closed);
    let (rgb_drag, alpha_drag) = (Debouncer::new(), Debouncer::new());
    // The wrapper node, so a global pointerdown can tell clicks inside the popover
    // apart from clicks elsewhere (another cell, the canvas, a sibling control).
    let root_ref = NodeRef::<html::Span>::new();
    let popover_ref = NodeRef::<html::Div>::new();
    // Close on any pointer-down outside the control: selecting another cell hits
    // the canvas, which is outside this node, so the popover dismisses.
    let handle = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if open.get_untracked() == crate::Openness::Closed {
            return;
        }
        let inside = root_ref
            .get_untracked()
            .zip(ev.target())
            .and_then(|(root, target)| target.dyn_into::<web_sys::Node>().ok().map(|n| (root, n)))
            .is_some_and(|(root, node)| root.contains(Some(&node)));
        if !inside {
            open.set(crate::Openness::Closed);
        }
    });
    on_cleanup(move || handle.remove());
    // An open popover floats under its trigger once it is laid out.
    Effect::new(move |_| {
        if let (Some(root), Some(popover)) = (root_ref.get(), popover_ref.get()) {
            place_popover(&root, &popover);
        }
    });
    // A swatch, the hex field and the eyedropper pick an RGB and keep the
    // alpha; each pick joins the recent row.
    let pick_rgb = Callback::new(move |rgb: Rgb| {
        remember(rgb);
        on_pick.run(Some(repaint_rgba(
            current.get_untracked(),
            Pick::keeping_alpha(rgb),
        )));
        open.set(crate::Openness::Closed);
    });
    let hex_of = move || current.get().unwrap_or(default.get()).rgb().to_string();
    view! {
        <span class="ambre-color" node_ref=root_ref>
            // The icon button names the trigger in a tooltip under the pointer,
            // the focus and a long press (`CHROME-187`, `CHROME-188`). It keeps
            // the canvas' focus on mousedown, so the selection survives the press.
            <crate::IconButton
                icon=icon
                label=title
                expanded=Some(Signal::from(open))
                class=match face {
                    ColourFace::Icon => "ambre-colour-icon",
                    ColourFace::Dot => "ambre-preview-list ambre-colour-dot",
                    ColourFace::Strip => "ambre-preview-list ambre-colour-strip",
                }
                on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
            >
                // Thin strip tinted to the current colour (themed default when
                // unset). The dot face draws it as a square swatch.
                <span
                    class="swatch-strip"
                    style:background-color=move || {
                        current.get().unwrap_or(default.get()).to_string()
                    }
                ></span>
                {(face != ColourFace::Icon).then(|| view! {
                    <span class="ambre-preview-arrow" aria-hidden="true">
                        <leptos_icons::Icon icon=icondata::LuChevronDown />
                    </span>
                })}
            </crate::IconButton>
            <Show when=move || open.get() == crate::Openness::Open fallback=|| ()>
                <div class="ambre-color-popover" node_ref=popover_ref>
                    // Reset entry: "Automatic" (text) / "No fill (transparent)" (fill).
                    <button
                        r#type="button"
                        class="reset"
                        aria-pressed=move || if current.get().is_none() { "true" } else { "false" }
                        on:mousedown=move |ev| ev.prevent_default()
                        on:click=move |_| {
                            on_pick.run(None);
                            open.set(crate::Openness::Closed);
                        }
                    >
                        <span class="reset-swatch" aria-hidden="true"></span>
                        {reset_label}
                    </button>
                    {move || {
                        let held: Vec<Rgb> = used.get().into_iter().map(Rgba::rgb).collect();
                        (!held.is_empty()).then(|| view! {
                            <h6>{ambre_commands::tr!("In this document")}</h6>
                            {swatch_grid("swatches", held, current, pick_rgb)}
                        })
                    }}
                    {match swatches {
                        SwatchSet::Palette => view! {
                            <h6>{ambre_commands::tr!("Palette")}</h6>
                            {swatch_grid("swatches hues", HUES.to_vec(), current, pick_rgb)}
                            {swatch_grid("swatches tones", TONES.concat(), current, pick_rgb)}
                            <h6>{ambre_commands::tr!("Standard")}</h6>
                            {swatch_grid("swatches", STANDARD.to_vec(), current, pick_rgb)}
                        }
                        .into_any(),
                        SwatchSet::Highlight => view! {
                            <h6>{ambre_commands::tr!("Highlights")}</h6>
                            {swatch_grid("swatches", HIGHLIGHTS.to_vec(), current, pick_rgb)}
                        }
                        .into_any(),
                    }}
                    {
                        let recent = RECENT.with_borrow(Clone::clone);
                        (!recent.is_empty()).then(|| view! {
                            <h6>{ambre_commands::tr!("Recent")}</h6>
                            {swatch_grid("swatches", recent, current, pick_rgb)}
                        })
                    }
                    // Any colour: its preview, its hex to type, the system's
                    // wheel and, where the browser has one, the eyedropper.
                    <div class="custom">
                        <span
                            class="preview"
                            aria-hidden="true"
                            style:background-color=move || {
                                current.get().unwrap_or(default.get()).to_string()
                            }
                        ></span>
                        <input
                            class="hex"
                            type="text"
                            spellcheck="false"
                            maxlength="7"
                            aria-label=ambre_commands::tr!("Hex colour")
                            prop:value=hex_of
                            on:change=move |ev| {
                                let typed = event_target_value(&ev);
                                let typed = typed.trim();
                                let spelled = if typed.starts_with('#') {
                                    typed.to_owned()
                                } else {
                                    format!("#{typed}")
                                };
                                if let Some(pick) = parse_hex_color(&spelled) {
                                    pick_rgb.run(pick.rgb);
                                }
                            }
                        />
                        <label
                            class="wheel"
                            style:background=WHEEL
                            title=ambre_commands::tr!("More colours...")
                        >
                            <input
                                type="color"
                                aria-label=ambre_commands::tr!("More colours...")
                                prop:value=hex_of
                                on:input=move |ev| {
                                    if let Some(pick) = parse_hex_color(&event_target_value(&ev)) {
                                        let picked = repaint_rgba(current.get_untracked(), pick);
                                        rgb_drag.call(DRAG_DEBOUNCE, move || {
                                            remember(picked.rgb());
                                            on_pick.run(Some(picked));
                                        });
                                    }
                                }
                            />
                        </label>
                        {has_eyedropper().then(|| view! {
                            <crate::IconButton
                                icon=icondata::LuPipette
                                label=ambre_commands::tr!("Pick a colour on the page").to_owned()
                                on_press=Callback::new(move |()| {
                                    eyedrop(move |rgb| pick_rgb.run(rgb));
                                })
                            />
                        })}
                    </div>
                    // Opacity slider, for a packing with an alpha: drives the
                    // alpha channel while preserving the current RGB channels.
                    {(alpha_edit == AlphaEdit::Slider)
                        .then(|| {
                            view! {
                                <label class="opacity">
                                    <input
                                        type="range"
                                        min="0"
                                        max="255"
                                        prop:value=move || {
                                            let [.., alpha] = current.get().unwrap_or(UNSET).channels();
                                            alpha.to_string()
                                        }
                                        on:input=move |ev| {
                                            let alpha = event_target_value(&ev)
                                                .parse::<u8>()
                                                .unwrap_or(u8::MAX);
                                            let base = current
                                                .get_untracked()
                                                .unwrap_or(default.get_untracked());
                                            let [r, g, b, _] = base.channels();
                                            let picked = Rgba::from_channels(r, g, b, alpha);
                                            alpha_drag.call(DRAG_DEBOUNCE, move || on_pick.run(Some(picked)));
                                        }
                                    />
                                    {ambre_commands::tr!("Opacity")}
                                </label>
                            }
                        })}
                </div>
            </Show>
        </span>
    }
    .into_any()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "color_tests.rs"]
mod tests;
