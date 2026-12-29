// ambre-toile/src/chrome/status.rs
// ============================================================================
// The Toile selection status bar (`toile-status-bar`): a thin DOM chrome band along
// the bottom edge, the whiteboard analog of Trame's status bar (`trame-status-bar`).
// Built on the app-agnostic `ambre-chrome` status toolkit so the two apps read
// and behave identically.
//
// Left: app label, then a count. With no selection it counts the board
//         (`TOILE-UI-107`). With one it counts the selection and shows its
//         combined world bounds. The pure model + formatting live in
//         `ui::status` and are host-tested there.
//
// Right : the shared perf chip (fps + a Toile-specific frame-timing panel).
//         The Grid and Snap toggles of this user follow, then the shared
//         interactive zoom chip. The start of the presentation lives in the
//         Ambre menu, not here (`TOILE-UI-438`).
// ============================================================================

use ambre_canvas::PerfSnapshot;
use ambre_chrome::{PerfChip, PerfDetail, StatusLabel, ZoomChip};
use ambre_core::Flag as _;
use ambre_core::{Board, Scale, View};
use leptos::prelude::*;

use crate::ui::status::{SelStats, bounds_label, count_label};

/// Whether the way the wheel moves the board is the one a command sets, which
/// the palette marks (`TOILE-UI-588`). `None` for any other command.
pub fn pointer_checked(board: RwSignal<crate::ui::grid::BoardLook>) -> ambre_chrome::IsCurrent {
    use crate::ui::menu_bar::{POINTER_AUTO, POINTER_MOUSE, POINTER_TRACKPAD};
    use crate::ui::view::PointerMode;
    Callback::new(move |id| {
        let mode = match id {
            POINTER_AUTO => PointerMode::Auto,
            POINTER_MOUSE => PointerMode::Mouse,
            POINTER_TRACKPAD => PointerMode::Trackpad,
            _ => return None,
        };
        Some(ambre_chrome::menu::Checked::from_bool(
            board.with(|b| b.pointer) == mode,
        ))
    })
}

/// The Toile status bar component: app label + selection aggregates on the left,
/// interactive zoom + fps chips on the right. `stats` is `None` while no
/// selection reply has arrived. `zoom` is the shared board-zoom factor the canvas
/// view publishes each frame; `perf` is the live render snapshot.
#[component]
pub fn StatusBar(
    stats: RwSignal<Option<SelStats>>,
    perf: RwSignal<PerfSnapshot>,
    zoom: RwSignal<Scale<Board, View>>,
    board: RwSignal<crate::ui::grid::BoardLook>,
    /// The sink of the board's commands, which the two view toggles and the
    /// zoom menu run through. A band with no sink offers no toggle.
    #[prop(optional)]
    on_command: Option<Callback<ambre_core::StaticKey<ambre_core::Commands>>>,
) -> impl IntoView {
    // The grid and the snap of this user: each toggle writes nothing to the
    // board (`CHROME-149`). The snap is a setting of the account, which the
    // shell keeps (`CHROME-277`, `TOILE-UI-434`).
    let grid = on_command.map(|on_command| {
        view_toggle(
            crate::ui::menu_bar::GRID,
            icondata::LuGrid3x3,
            ambre_commands::words!("Grid"),
            Signal::derive(move || {
                ambre_chrome::Pressed::from_bool(
                    board.with(|b| b.grid == crate::ui::grid::GridShown::Shown),
                )
            }),
            on_command,
        )
    });
    let snap = on_command.map(|on_command| {
        view_toggle(
            crate::ui::menu_bar::SNAP,
            icondata::LuRuler,
            ambre_commands::words!("Snap"),
            // Pressed while this user keeps the snap on (`CHROME-502`).
            Signal::derive(move || {
                ambre_chrome::Pressed::from_bool(
                    board.with(|b| b.snap == crate::ui::grid::SnapToGrid::On),
                )
            }),
            on_command,
        )
    });
    // The fit to the window, then the zoom to the selection while one is
    // selected, under the ladder of the zoom menu (`CHROME-271`).
    let table = crate::ui::commands::COMMANDS;
    let foot: Vec<ambre_chrome::ZoomFoot> = on_command.map_or_else(Vec::new, |_| {
        [
            (
                crate::ui::menu_bar::ZOOM_FIT,
                Signal::stored(ambre_core::Availability::Enabled),
            ),
            (
                crate::ui::menu_bar::ZOOM_TO_SELECTION,
                Signal::derive(move || {
                    ambre_core::Availability::from_bool(
                        stats.with(|s| s.is_some_and(|s| s.selected().get() > 0)),
                    )
                }),
            ),
        ]
        .into_iter()
        .filter_map(|(id, availability)| {
            ambre_chrome::commands::find(table, id).map(|command| ambre_chrome::ZoomFoot {
                command,
                availability,
            })
        })
        .collect()
    });
    // The aggregates line, recomputed whenever the stats change. It shows the
    // count of the board with no selection, and the count and the box of a
    // selection with one. Before the first reply the line is empty.
    let aggregates = move || {
        stats.get().and_then(|s| {
            count_label(&s).map(|count| {
                let bounds = bounds_label(&s);
                view! {
                    <span class="stat">{count}</span>
                    {bounds.map(|b| view! { <span class="stat">{b}</span> })}
                }
            })
        })
    };

    view! {
        <StatusLabel label="Toile" />
        <span class="statusbar-stats">{aggregates}</span>
        <span class="spacer"></span>
        // Shared interactive zoom + fps chips (identical to Trame). Toile uses
        // the default preset ladder; the perf panel shows the board frame timings.
        <PerfChip fps=Signal::derive(move || perf.get().fps)>
            <PerfDetail slot>
                {move || {
                    let p = perf.get();
                    view! {
                        <div class="statusbar-perf-panel">
                            <div>"frame " {format!("{:.1}", p.frame.get())} " ms"</div>
                            <div>"drain " {format!("{:.1}", p.drain.get())}
                                "  draw " {format!("{:.1}", p.draw.get())}
                                "  gpu " {format!("{:.1}", p.gpu.get())}</div>
                            <div>"inlat " {format!("{:.1}", p.input_latency.get())} " ms"
                                "  miss " {p.glyph_misses.to_string()}</div>
                        </div>
                    }
                }}
            </PerfDetail>
        </PerfChip>
        {grid}
        {snap}
        // The zoom closes the band, at its right end, in every application
        // that zooms (`CHROME-206`).
        <ZoomChip
            zoom=zoom
            range=crate::message::ZOOM_RANGE
            title=ambre_commands::tr!("Board zoom")
            app="Toile"
            foot=foot
            on_command=on_command.unwrap_or_else(|| Callback::new(|_| {}))
        />
    }
}

/// One view toggle of the band: the icon, the short label and the pressed
/// state of `id`. Its title is the one its command table gives it
/// (`CHROME-272`).
/// One function serves both toggles, so the band adds one view type.
fn view_toggle(
    id: ambre_core::StaticKey<ambre_core::Commands>,
    icon: icondata::Icon,
    label: ambre_commands::TitleWords,
    pressed: Signal<ambre_chrome::Pressed>,
    on_command: Callback<ambre_core::StaticKey<ambre_core::Commands>>,
) -> AnyView {
    let title = ambre_chrome::commands::find(crate::ui::commands::COMMANDS, id)
        .map(|c| c.title.pick(&ambre_chrome::language()).into_string())
        .unwrap_or_default();
    view! {
        <ambre_chrome::ViewToggle
            icon=icon
            label=ambre_commands::shown(&label)
            title=title
            pressed=pressed
            command=id
            on_press=Callback::new(move |()| on_command.run(id))
        />
    }
    .into_any()
}
