// ambre-chrome/src/format.rs
// ============================================================================
// Shared, app-agnostic text-format controls (ambre-spec-chrome.md). The rest of the
// text-format cluster promoted out of Trame's cell toolbar. Trame cells and Toile
// elements drive the SAME controls (mirrors `FontPicker` / `ColorPopover`):
//
//   FontSizeSelect -- the point-size list (a curated preset list + an "unset"
//                     entry), value-agnostic (`Option<FontSize>`, `None` = the unset /
//                     auto entry). The caller maps `None` to its own meaning
//                     (Trame: the body default; Toile: auto-size to the card).
//   FormatToggle   -- a single pressed-state toolbar button (bold / italic /
//                     underline / strikethrough), reflecting a `pressed` signal
//                     and reporting clicks through `on_toggle`. The caller owns
//                     what a toggle means to its model (a `StaticKey<Commands>`, a style
//                     patch, ...): the control never reaches past the DOM.
//
//   FormatBar      -- the bar of format controls over a selection. Prose and
//                     Murmure hand it the anchor and the controls; it holds
//                     no state of its own.
//
// `FormatToggle` does `on:mousedown prevent_default` so a click never steals focus
// from the host's text pipe (the palette / grid-focus hazard both apps guard
// against). `FontSizeSelect` draws the styled `Select`, which does the same.
// ============================================================================

use ambre_core::FontSize;
use ambre_core::index::Pos;
use ambre_core::{Css, Point, Px};
use leptos::prelude::*;
use leptos_icons::Icon;

/// The point sizes offered by [`FontSizeSelect`], shared by both apps so the cell
/// and element size pickers list the very same steps.
pub const FONT_SIZES: &[FontSize] = &[
    FontSize::from_whole_points(8),
    FontSize::from_whole_points(9),
    FontSize::from_whole_points(10),
    FontSize::from_whole_points(11),
    FontSize::from_whole_points(12),
    FontSize::from_whole_points(14),
    FontSize::from_whole_points(16),
    FontSize::from_whole_points(18),
    FontSize::from_whole_points(24),
    FontSize::from_whole_points(36),
];

/// The shared font-size list, in the styled [`Select`](crate::Select).
/// `current` is the active explicit size (`None` = unset -> the `auto_label`
/// entry is selected). `on_pick` receives the chosen size (`None` when the
/// unset entry is picked). `auto_label` names the unset entry ("Auto" for
/// Toile's card auto-size, "Default" for Trame's body default).
#[component]
pub fn FontSizeSelect(
    current: Signal<Option<FontSize>>,
    on_pick: Callback<Option<FontSize>>,
    #[prop(default = "Auto")] auto_label: &'static str,
    /// The unit each size names after its number, as `14.5 pt`. `None`
    /// shows the number alone.
    #[prop(optional)]
    unit: Option<&'static str>,
    /// The size the unset entry draws at, which the closed list shows in
    /// place of `auto_label`. `None` shows `auto_label`.
    #[prop(optional)]
    drawn: Option<Signal<Option<FontSize>>>,
) -> impl IntoView {
    // The unset entry comes first, then each preset in order.
    let choices: Vec<crate::ChoiceView> = std::iter::once(crate::ChoiceView::text(auto_label))
        .chain(
            FONT_SIZES
                .iter()
                .map(|s| crate::ChoiceView::text(size_label(*s, unit))),
        )
        .collect();
    // A size the list does not hold names itself, never `Custom`.
    let unlisted = Signal::derive(move || {
        current.get().map_or_else(
            || ambre_commands::tr!("Custom").to_owned(),
            |size| size_label(size, unit),
        )
    });
    let selected = Signal::derive(move || {
        let place = match current.get() {
            None => Some(0),
            Some(size) => FONT_SIZES.iter().position(|s| *s == size).map(|i| i + 1),
        };
        place.map(Pos::<crate::ChoiceRow>::from_usize)
    });
    let pick = Callback::new(move |p: Pos<crate::ChoiceRow>| match p.to_index() {
        Some(0) => on_pick.run(None),
        Some(i) => {
            if let Some(size) = i.checked_sub(1).and_then(|i| FONT_SIZES.get(i)) {
                on_pick.run(Some(*size));
            }
        }
        None => {}
    });
    view! {
        <span class="ambre-font-size">
            <crate::Select
                label=ambre_commands::tr!("Font size")
                choices=choices
                selected=selected
                on_pick=pick
                placeholder=unlisted
                shown_as=Signal::derive(move || {
                    drawn
                        .and_then(|d| d.get())
                        .filter(|_| current.get().is_none())
                        .map(|size| size_label(size, unit))
                })
            />
        </span>
    }
    .into_any()
}

/// The words of `size` in a size list: its points to one decimal, `14.5`,
/// and no decimal when whole, then `unit` when one is given.
#[must_use]
pub fn size_label(size: FontSize, unit: Option<&str>) -> String {
    let text = format!("{:.1}", size.points());
    let number = text.strip_suffix(".0").unwrap_or(&text);
    match unit {
        Some(unit) => format!("{number} {unit}"),
        None => number.to_owned(),
    }
}

/// A single pressed-state format toggle button (bold / italic / underline /
/// strikethrough). `pressed` drives the `aria-pressed` state (and the CSS active
/// look); `on_toggle` fires on click. The caller decides what the toggle does --
/// the control only reflects state and reports intent.
/// `label` and `icon` are owned rather than static, so a caller can hand over
/// what a command registry describes instead of a literal
/// (`ambre-spec-commands.md`, UI-THREAD-019). A control that backs no command --
/// underline, strikethrough -- still passes its own, having no description to
/// read.
#[component]
pub fn FormatToggle(
    #[prop(into)] label: String,
    #[prop(into)] icon: Option<icondata::Icon>,
    pressed: Signal<Pressed>,
    on_toggle: Callback<()>,
) -> impl IntoView {
    let title = label.clone();
    view! {
        <button
            r#type="button"
            aria-label=label
            title=title
            aria-pressed=move || pressed.get().aria()
            on:mousedown=move |ev| ev.prevent_default()
            on:click=move |_| on_toggle.run(())
        >
            {icon.map(|ic| view! { <Icon icon=ic /> })}
        </button>
    }
    .into_any()
}

/// How far above its anchor the format bar sits, in CSS pixels.
pub const FORMAT_BAR_LIFT: Px<Css> = Px::<Css>::new(40.0);

/// Whether a control's mark covers the selection, as `aria-pressed` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    On,
    Mixed,
    Off,
}

impl Pressed {
    /// A two-state toggle's value: `On` or `Off`, never `Mixed`. An absent
    /// `aria-pressed` says "this is not a toggle" (`CHROME-070`), so a toggle
    /// writes `Off` rather than nothing.
    pub const fn from_bool(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }

    /// The `aria-pressed` value.
    pub const fn aria(self) -> &'static str {
        match self {
            Self::On => "true",
            Self::Mixed => "mixed",
            Self::Off => "false",
        }
    }
}

/// One control of the format bar: what it announces, whether its mark covers
/// the selection, and what a press reports.
#[derive(Clone)]
pub struct FormatControl {
    pub label: String,
    pub pressed: Pressed,
    pub on_press: Callback<()>,
    /// The glyph the control shows in place of its label, which becomes the
    /// tooltip. `None` shows the label.
    pub icon: Option<icondata::Icon>,
    /// The chord the tooltip names beside the label.
    pub chord: Option<ambre_commands::KeyBinding>,
    /// The line the tooltip shows under the label, where the label is not
    /// enough (`CHROME-185`).
    pub description: Option<ambre_core::Validated<ambre_commands::CommandDescription>>,
    /// The command the control runs, which a test reads back (`CHROME-207`).
    /// `None` for a control that backs no command.
    pub reach: Option<ambre_commands::Reach>,
}

impl FormatControl {
    /// The control of `command`: its words are the ones the command describes
    /// (`CHROME-186`), and `icon` its glyph.
    pub fn of(
        command: &ambre_commands::Command,
        icon: Option<icondata::Icon>,
        pressed: Pressed,
        on_press: Callback<()>,
    ) -> Self {
        let tip = crate::CommandTip::of(command);
        Self {
            label: tip.title().as_str().to_owned(),
            pressed,
            on_press,
            icon,
            chord: tip.chord(),
            description: tip.description().cloned(),
            reach: Some(tip.reach()),
        }
    }
}

/// The sides a floating bar stays between, on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarSides {
    /// The left side.
    pub left: Px<Css>,
    /// The right side.
    pub right: Px<Css>,
}

/// The format bar over a selection, centred on `anchor` in the viewport
/// (`CHROME-105`). Near an edge of the window it moves inward, and a window
/// narrower than the bar wraps it, so each control stays whole (`CHROME-705`).
/// The anchor is a signal: a bar follows its selection and keeps its controls
/// (`CHROME-753`).
/// A host with a panel beside its canvas gives the `sides` of the canvas, and
/// the bar covers no panel.
/// A press keeps the selection: the bar never takes the focus.
/// `children` follow the controls: a list or a colour, which a press button
/// cannot hold (`CHROME-246`).
///
/// The bar is a context bar. Given a `cover`, it publishes how far it reaches
/// above the selection, so a fit frames clear of it (`CHROME-171`).
#[component]
pub fn FormatBar(
    #[prop(into)] anchor: Signal<Point<Px<Css>>>,
    #[prop(optional)] controls: Vec<FormatControl>,
    #[prop(optional)] children: Option<Children>,
    #[prop(optional)] cover: Option<RwSignal<ambre_client_core::cover::Cover>>,
    #[prop(optional)] sides: Option<Signal<BarSides>>,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::Div>::new();
    if let Some(cover) = cover {
        crate::cover::watch_above(node, move || Some(anchor.get().y), cover);
    }
    let left = move || format!("{}px", anchor.get().x.get());
    let top = move || {
        let top = (anchor.get().y - FORMAT_BAR_LIFT).max(Px::<Css>::ZERO);
        format!("{}px", top.get())
    };
    let edges = move || {
        sides.map_or_else(
            || ("0px".to_owned(), "100vw".to_owned()),
            |sides| {
                let BarSides { left, right } = sides.get();
                (
                    format!("{}px", left.get()),
                    format!("min(100vw, {}px)", right.get()),
                )
            },
        )
    };
    let widest = move || {
        let (start, end) = edges();
        format!("calc({end} - {start} - 16px)")
    };
    // A percentage of the shift is of the box of the bar: its width across, its
    // height down.
    let shift = move || {
        let (left, top) = (left(), top());
        let (start, end) = edges();
        format!(
            "translate(clamp({start} + 8px - {left}, -50%, {end} - {left} - 100% - 8px), \
             min(0px, 100dvh - {top} - 100% - 8px))"
        )
    };
    // An icon control is the one icon button of the toolkit. The bar then
    // shows the glyphs of the context panel, at the size of a bar. It draws
    // no frame until the pointer comes, the look of a floating bar.
    let controls = controls.into_iter().map(|control| {
        let on_press = control.on_press;
        match control.icon {
            Some(icon) => view! {
                <crate::IconButton
                    icon=icon
                    label=control.label
                    chord=control.chord
                    description=control.description
                    reach=control.reach
                    pressed=Some(Signal::stored(control.pressed))
                    size=crate::ControlSize::Large
                    look=crate::IconLook::Ghost
                    on_press=Callback::new(move |()| on_press.run(()))
                    {..}
                    class:ambre-format-control=true
                />
            }
            .into_any(),
            None => {
                let text = control.label.clone();
                view! {
                    <button
                        r#type="button"
                        class="ambre-format-control"
                        aria-pressed=control.pressed.aria()
                        aria-label=control.label
                        on:mousedown=|ev: web_sys::MouseEvent| ev.prevent_default()
                        on:click=move |_| on_press.run(())
                    >
                        {text}
                    </button>
                }
                .into_any()
            }
        }
    });
    view! {
        <div
            node_ref=node
            class="ambre-format-bar"
            style:position="fixed"
            style:left=left
            style:top=top
            style:width="max-content"
            style:max-width=widest
            style:flex-wrap="wrap"
            style:transform=shift
            style:z-index="62"
            role="toolbar"
            aria-label=ambre_commands::tr!("Format")
        >
            {controls.collect_view()}
            {children.map(|c| c())}
        </div>
    }
    .into_any()
}

#[cfg(test)]
#[path = "format_tests.rs"]
mod tests;
