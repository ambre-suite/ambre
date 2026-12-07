// ambre-chrome/src/status.rs
// ============================================================================
// Shared status-bar building blocks (app-agnostic, ambre-spec-chrome.md,
// CHROME-014).
//
// The status bar itself is app-specific: its left side shows Trame's cell
// aggregates or Toile's selection count/bounds. Three pieces are identical
// across the canvas apps and live here, so the two read and behave the same:
//   - `StatusLabel` -- the app-name caption pinned to the left edge.
//   - `ZoomChip`    -- the interactive zoom readout + preset menu (right side).
//   - `PerfChip`    -- the interactive fps readout + an app-supplied detail
//                      panel (right side).
// All three are DOM Leptos and reuse the `statusbar-*` CSS classes shared with
// the app styles, so Trame and Toile status bars are visually identical.
// ============================================================================

use crate::Show;
use ambre_core::Flag as _;
use ambre_core::{Availability, Commands, Scale, ScalesTo, StaticKey, View, ZoomRange};
use leptos::prelude::*;

/// The app-name caption pinned to the left of a status bar (for example "Trame",
/// "Toile"): a dim, small label, styled by the shared `statusbar-label` class.
#[component]
pub fn StatusLabel(#[prop(into)] label: String) -> impl IntoView {
    view! { <span class="statusbar-label">{label}</span> }
}

/// A command row under the ladder of the zoom menu: a fit to the window or
/// to the selection. The row shows while its availability reads enabled, so
/// a zoom to the selection leaves the menu while nothing is selected.
#[derive(Clone, Copy)]
pub struct ZoomFoot {
    /// The command the row runs. Its title names the row, and its chord, when
    /// it has one, closes it (`CHROME-250`).
    pub command: &'static ambre_commands::Command,
    /// Whether the row shows now.
    pub availability: Signal<Availability>,
}

/// Interactive zoom chip: a button showing `<pct>%` and a chevron, which opens
/// a preset menu. `zoom` is the factor (`1.0` = 100%) the canvas view
/// publishes each frame; the menu writes it and the view polls it. Every
/// application that zooms shows this chip (`CHROME-206`). The menu lists the
/// stops of the one ladder inside `range`, so every chip reads the same ladder
/// (`ZOOM-006`). Under the ladder sit the fit commands the application hands
/// in, then a note naming the range. `S` is the space the zoom scales into
/// the view: [`ambre_core::Doc`] for a grid or a page, [`ambre_core::Board`]
/// for a board.
#[component]
pub fn ZoomChip<S: ScalesTo<View>>(
    /// The live zoom factor (`1.0` = 100%). The menu sets it; the view mirrors it.
    zoom: RwSignal<Scale<S, View>>,
    /// The application's own clamp. The menu offers the ladder stops inside
    /// it, and a pick lands inside it (`ZOOM-002`).
    range: ZoomRange<S>,
    /// Tooltip for the button (app-specific wording). Defaults to `"Zoom"`.
    #[prop(optional, into)]
    title: Option<String>,
    /// The name of the application, which the note under the ladder gives.
    /// A chip handed none shows no note.
    #[prop(optional)]
    app: Option<&'static str>,
    /// The fit commands under the ladder, in order (`CHROME-271`).
    #[prop(optional)]
    foot: Vec<ZoomFoot>,
    /// The sink a foot row runs its command through. A chip handed none
    /// shows no foot row.
    #[prop(optional)]
    on_command: Option<Callback<StaticKey<Commands>>>,
) -> impl IntoView {
    // The space stops at this wrapper. The menu below reads bare factors, so
    // the main instance carries one copy of its view. A stop reads back as
    // the scale it came from.
    let factors = range.presets().map(Scale::get).collect();
    let pick = Callback::new(move |factor: f64| {
        if let Some(z) = Scale::new(factor) {
            zoom.set(range.clamp(z));
        }
    });
    let foot = on_command.map_or_else(Vec::new, |_| foot);
    zoom_chip(
        Signal::derive(move || zoom.get().get()),
        factors,
        pick,
        title.unwrap_or_else(|| ambre_commands::tr!("Zoom", "Zoom").to_owned()),
        ZoomMenuFoot {
            rows: foot,
            on_command,
            app,
        },
    )
}

/// A factor as the chip reads it: `125%` (`CHROME-270`).
fn percent(factor: f64) -> String {
    ambre_commands::trf!("{}%", "{}\u{a0}%", format!("{:.0}", factor * 100.0))
}

/// What the zoom menu shows under its ladder.
struct ZoomMenuFoot {
    rows: Vec<ZoomFoot>,
    on_command: Option<Callback<StaticKey<Commands>>>,
    /// The application the note names, with the first and the last stop
    /// the menu lists.
    app: Option<&'static str>,
}

/// The chip of [`ZoomChip`], over bare factors. `factors` lists the stops
/// of the menu, and `pick` receives the stop a person picks.
fn zoom_chip(
    zoom: Signal<f64>,
    factors: Vec<f64>,
    pick: Callback<f64>,
    title: String,
    foot: ZoomMenuFoot,
) -> AnyView {
    // The preset menu is collapsed by default: only the readout shows.
    let show = RwSignal::new(crate::Openness::Closed);
    let ZoomMenuFoot {
        rows,
        on_command,
        app,
    } = foot;
    let note = app
        .zip(factors.first().zip(factors.last()))
        .map(|(app, (low, high))| {
            ambre_commands::trf!(
                "The same ladder of steps everywhere; {} shows only {} to {}.",
                "Le m\u{ea}me bar\u{e8}me partout\u{a0}; {} n\u{2019}affiche que {} \u{e0} {}.",
                app,
                percent(*low),
                percent(*high)
            )
        });
    // Stored so the (repeatable) `Show` child can iterate it without moving it.
    let presets = StoredValue::new(factors);
    let rows = StoredValue::new(rows);
    let note = StoredValue::new(note);
    let menu_ref = NodeRef::<leptos::html::Ul>::new();
    // An opened menu takes the focus, so the keys reach it (`CHROME-026`).
    Effect::new(move |_| {
        if let Some(menu) = menu_ref.get() {
            crate::menu::focus_first_item(&menu);
        }
    });

    view! {
        <div class="statusbar-zoom">
            <button
                class="statusbar-zoom-btn"
                title=title
                aria-haspopup="menu"
                aria-expanded=move || show.get().aria()
                on:click=move |_| show.update(|v| *v = v.toggled())
            >
                <span>{move || percent(zoom.get())}</span>
                <leptos_icons::Icon icon=icondata::MdiChevronDown />
            </button>
            <Show when=move || show.get() == crate::Openness::Open fallback=|| ()>
                <ul
                    class="statusbar-zoom-menu"
                    role="menu"
                    node_ref=menu_ref
                    on:keydown=move |ev| {
                        if let Some(menu) = menu_ref.get_untracked() {
                            crate::menu::on_menu_keydown(&ev, &menu, || show.set(crate::Openness::Closed));
                        }
                    }
                >
                    {presets
                        .get_value()
                        .into_iter()
                        .rev()
                        .map(|z| {
                            // `selected` highlights the row matching the live zoom.
                            let selected = move || (zoom.get() - z).abs() < f64::EPSILON;
                            view! {
                                <li role="none">
                                    <button
                                        role="menuitemradio"
                                        class="statusbar-zoom-item"
                                        class:selected=selected
                                        aria-checked=move || crate::Checked::from_bool(selected()).aria()
                                        on:click=move |_| {
                                            pick.run(z);
                                            show.set(crate::Openness::Closed);
                                        }
                                    >
                                        {percent(z)}
                                    </button>
                                </li>
                            }
                        })
                        .collect_view()}
                    {on_command.filter(|_| !rows.with_value(Vec::is_empty)).map(|on_command| zoom_foot(rows.get_value(), on_command, show))}
                    {note.get_value().map(|note| view! {
                        <li role="none" class="statusbar-zoom-note">{note}</li>
                    }.into_any())}
                </ul>
            </Show>
        </div>
    }
    .into_any()
}

/// The fit rows under the ladder: a separator, then each row while its
/// availability reads enabled. A row closes the menu and runs its command.
fn zoom_foot(
    rows: Vec<ZoomFoot>,
    on_command: Callback<StaticKey<Commands>>,
    show: RwSignal<crate::Openness>,
) -> AnyView {
    let rows = rows
        .into_iter()
        .map(|row| {
            let id = row.command.id;
            let label = crate::kit::command_label(row.command);
            let chord = row.command.chord();
            move || {
                (row.availability.get() == Availability::Enabled).then(|| {
                    view! {
                        <li role="none">
                            {crate::kit::labelled_button(crate::kit::LabelledButton {
                                class: "statusbar-zoom-item statusbar-zoom-fit",
                                role: Some("menuitem"),
                                reach: Some(ambre_commands::Reach::Command(id).marker()),
                                label: label.clone(),
                                title: label.clone(),
                                chord,
                                pressed: None,
                                icon: None,
                                on_click: Callback::new(move |()| {
                                    show.set(crate::Openness::Closed);
                                    on_command.run(id);
                                }),
                            })}
                        </li>
                    }
                    .into_any()
                })
            }
        })
        .collect::<Vec<_>>();
    view! {
        <li role="separator" class="statusbar-zoom-sep"></li>
        {rows}
    }
    .into_any()
}

/// A labelled toggle of how this user sees the document, in the status bar:
/// an icon, a short label and its pressed state (`CHROME-272`). It writes
/// nothing to the document (`CHROME-149`).
#[component]
pub fn ViewToggle(
    /// The icon before the label.
    icon: icondata::Icon,
    /// The short label the band shows, and the accessible name.
    label: &'static str,
    /// The tooltip: the name of the command.
    #[prop(into)]
    title: String,
    /// Whether the view shows what the toggle names.
    #[prop(into)]
    pressed: Signal<crate::Pressed>,
    /// The command the toggle runs, when one names it, for its reach marker.
    #[prop(optional)]
    command: Option<StaticKey<Commands>>,
    /// What a press does.
    on_press: Callback<()>,
) -> impl IntoView {
    crate::kit::labelled_button(crate::kit::LabelledButton {
        class: "statusbar-toggle",
        role: None,
        reach: command.map(|id| ambre_commands::Reach::Command(id).marker()),
        label: label.to_owned(),
        title,
        chord: None,
        pressed: Some(pressed),
        icon: Some(icon),
        on_click: on_press,
    })
}

/// The expandable render-diagnostics panel behind [`PerfChip`]. App-supplied so
/// each app shows the timings relevant to its renderer (Trame's grid detail,
/// Toile's board detail) while sharing the fps readout and toggle behaviour.
#[slot]
pub struct PerfDetail {
    children: ChildrenFn,
}

/// The build a binary was compiled as. A development build shows the render
/// diagnostics and prints its debug events; a release shows and prints
/// neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    /// The shipped binary.
    Release,
    /// A development binary. A release cannot build it, so it links no code
    /// that only a development build runs.
    #[cfg(debug_assertions)]
    Debug,
}

impl Build {
    /// The build of this binary.
    #[cfg(debug_assertions)]
    pub const CURRENT: Self = Self::Debug;
    /// The build of this binary.
    #[cfg(not(debug_assertions))]
    pub const CURRENT: Self = Self::Release;

    /// Whether the status bar shows the frame rate and its timings
    /// (`CHROME-238`). A person who uses the shipped suite has no use for
    /// them.
    #[must_use]
    pub const fn shows_diagnostics(self) -> bool {
        match self {
            Self::Release => false,
            #[cfg(debug_assertions)]
            Self::Debug => true,
        }
    }
}

/// Interactive perf chip: a `<fps> fps` button that toggles an app-supplied
/// detail panel (`PerfDetail`). Shared by Trame and Toile so the fps readout and
/// its toggle behave identically; the panel body differs per renderer. With no
/// `detail` slot the button is a passive readout (no toggle). A release
/// renders nothing in its place (`CHROME-238`).
#[component]
pub fn PerfChip(
    /// The live frame rate. Derive it from the app's perf snapshot signal.
    #[prop(into)]
    fps: Signal<ambre_core::FrameRate>,
    #[prop(optional)] perf_detail: Option<PerfDetail>,
    /// The build the chip renders for: this binary's unless a test names one.
    #[prop(optional)]
    compiled_as: Option<Build>,
) -> impl IntoView {
    if !compiled_as.unwrap_or(Build::CURRENT).shows_diagnostics() {
        return ().into_any();
    }
    // The detail panel is collapsed by default: only the fps chip shows.
    let show = RwSignal::new(crate::Openness::Closed);
    let has_detail = perf_detail.is_some();

    view! {
        <div class="statusbar-perf">
            <button
                class="statusbar-fps"
                title=ambre_commands::tr!("Toggle render diagnostics", "Afficher ou masquer les diagnostics de rendu")
                on:click=move |_| {
                    if has_detail {
                        show.update(|v| *v = v.toggled());
                    }
                }
            >
                {move || format!("{:.0} fps", fps.get().get())}
            </button>
            {perf_detail
                .map(|d| {
                    let body = d.children;
                    view! {
                        <Show when=move || show.get() == crate::Openness::Open fallback=|| ()>
                            {let body = body.clone();
                            move || body()}
                        </Show>
                    }
                })}
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambre_core::Doc;

    /// A release shows no frame rate, and a development build shows it
    /// (`CHROME-238`).
    #[test]
    fn only_a_development_build_shows_the_diagnostics() {
        assert!(!Build::Release.shows_diagnostics());
        #[cfg(debug_assertions)]
        assert!(Build::Debug.shows_diagnostics());
    }

    /// A zoom factor is built inside its range, so a reader can divide by it
    /// (`UI-THREAD-060`).
    #[test]
    fn a_zoom_factor_is_clamped_where_it_is_built() {
        assert_eq!(Scale::<Doc, View>::within(5.0, 0.5, 2.0).get(), 2.0);
        assert_eq!(Scale::<Doc, View>::within(0.1, 0.5, 2.0).get(), 0.5);
        assert_eq!(Scale::<Doc, View>::within(f64::NAN, 0.5, 2.0).get(), 1.0);
        assert_eq!(
            Scale::<Doc, View>::within(f64::INFINITY, 0.5, 2.0).get(),
            2.0
        );
        assert!(Scale::<Doc, View>::within(0.0, -1.0, f64::INFINITY).get() > 0.0);
    }
}
