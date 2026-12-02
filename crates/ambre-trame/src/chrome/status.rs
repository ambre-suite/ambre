// ambre-trame/src/chrome/status.rs
// ============================================================================
// The status bar (`trame-status-bar`): a thin band under the grid, which
// holds the sheet tabs before its zoom (`CHROME-162`).
//
// Left  : the sheet tabs, then the sum and the average of the numbers a
//         selection holds. A lone cell shows nothing. The Logic thread computes the totals
//         for a multi-cell selection, since the UI holds only the viewport
//         (`trame-status-bar`). They arrive as `SelectionStats`.
//
// Right : a live perf chip (`<fps> fps`) that is clickable to expand a small
//         panel with the full frame timings. The perf HUD migrated here out of
//         the wgpu overlay. Shaping debug glyphs on the GPU every frame was pure
//         waste for a developer read-out.
//
// DOM Leptos, like every other E3 chrome surface (context menu, filter popover,
// the context panel, Find&Replace) -- not a canvas `DrawSurface` band.
// ============================================================================

use crate::message::CellFloat;
use ambre_canvas::PerfSnapshot;
use ambre_chrome::{PerfChip, PerfDetail, ZoomChip};
use ambre_core::Bounded;
use ambre_core::Flag as _;
use ambre_core::{Doc, Scale, View};
use leptos::prelude::*;

/// Selection aggregates rendered by the status bar, mirrored from
/// [`TrameEvent::SelectionStats`](crate::message::TrameEvent::SelectionStats). `count`
/// is the non-empty cell count; `numbers` the totals of the numeric cells, shown
/// only when there is one.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct SelStats {
    pub count: ambre_core::Count<crate::message::Cells>,
    pub numbers: Option<crate::message::NumericStats>,
}

/// Format an aggregate value: an integer shows without decimals, otherwise two
/// decimals (trailing zeros kept for stable width). A total past the largest
/// finite number is `None` and reads `#NUM!`, as a formula whose arithmetic
/// overflows does (`TRAME-UI-179`).
fn fmt_num(v: Option<Bounded<CellFloat>>) -> String {
    let Some(v) = v.map(Bounded::get) else {
        return "#NUM!".to_owned();
    };
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v:.0}")
    } else {
        format!("{v:.2}")
    }
}

/// The status bar component: the sheet tabs, the selection aggregates, a clickable grid
/// zoom menu, and a clickable perf chip backed by `perf`. `stats` is `None` for a
/// single-cell selection. `zoom` is the shared grid zoom factor (`1.0` = 100%):
/// the menu writes it and the canvas view polls it each frame.
#[component]
pub fn StatusBar(
    stats: RwSignal<Option<SelStats>>,
    perf: RwSignal<PerfSnapshot>,
    zoom: RwSignal<Scale<Doc, View>>,
    /// The workbook's locale and the reader's half, mirrored from
    /// `TrameEvent::LocaleState` by the relay.
    locale: RwSignal<Option<crate::ui::locale::LocaleView>>,
    /// The sheet tabs, which the band holds before its zoom (`CHROME-162`).
    /// A band given none keeps the room empty.
    #[prop(optional, into)]
    tabs: ViewFn,
    /// The sink of the grid's commands, which the zoom to the selection runs
    /// through. A band handed none offers it nowhere.
    #[prop(optional)]
    on_command: Option<Callback<ambre_core::StaticKey<ambre_core::Commands>>>,
) -> impl IntoView {
    // A view in another locale than the workbook's says so (`LOCALE-021`).
    let notice = move || {
        locale
            .get()
            .as_ref()
            .and_then(crate::ui::locale::locale_notice)
            .map(|text| view! { <span class="stat statusbar-locale" role="status">{text}</span> })
    };
    // The aggregates line, recomputed whenever the selection stats change.
    // It holds the sum and the average of the numbers selected, and nothing
    // for a selection that holds none (`TRAME-UI-195`).
    let aggregates = move || {
        stats.get().and_then(|s| s.numbers).map(|n| {
            view! {
                <span class="stat">{ambre_commands::trf!("Sum {}", "Somme {}", fmt_num(n.sum()))}</span>
                <span class="stat">{ambre_commands::trf!("Average {}", "Moyenne {}", fmt_num(n.avg()))}</span>
            }
        })
    };
    // A zoom to the selection frames a range, so it shows while one is
    // selected (`CHROME-259`).
    let foot = on_command
        .and_then(|_| {
            ambre_chrome::commands::find(
                super::commands::COMMANDS,
                super::commands::ZOOM_TO_SELECTION,
            )
        })
        .map(|command| ambre_chrome::ZoomFoot {
            command,
            availability: Signal::derive(move || {
                ambre_core::Availability::from_bool(stats.with(Option::is_some))
            }),
        })
        .into_iter()
        .collect::<Vec<_>>();

    view! {
        // The sheet tabs take the room the band leaves, so a long list
        // scrolls and never pushes the zoom off the band (`CHROME-162`).
        <div class="statusbar-tabs">{tabs.run()}</div>
        <span class="statusbar-stats">{aggregates}</span>
        {notice}
        // Shared interactive zoom + fps chips (identical to Toile,
        // `toile-status-bar`). The
        // grid-zoom ladder stays Trame's own so it never diverges from the
        // sheet's virtual-scroll steps; the perf panel shows Trame's grid detail.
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
                            <div>"bg " {format!("{:.2}", p.background.get())}
                                "  cells " {format!("{:.2}", p.cells.get())}
                                "  hdrs " {format!("{:.2}", p.headers.get())}</div>
                            <div>"drawn " {p.cells_drawn.to_string()}
                                "  miss " {p.glyph_misses.to_string()}
                                "  inlat " {format!("{:.1}", p.input_latency.get())} " ms"</div>
                        </div>
                    }
                }}
            </PerfDetail>
        </PerfChip>
        // The zoom closes the band, at its right end, in every application
        // that zooms (`CHROME-206`).
        <ZoomChip
            zoom=zoom
            range=crate::ui::grid::TrameUiState::ZOOM_RANGE
            title=ambre_commands::tr!("Grid zoom (scales the sheet only, not the toolbar)", "Zoom de la grille (agrandit la feuille seule, pas la barre d'outils)")
            app="Trame"
            foot=foot
            on_command=on_command.unwrap_or_else(|| Callback::new(|_| {}))
        />
    }
}
