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
// Right : the two view toggles of the grid, Gridlines and Headers
//         (`CHROME-276`), then the zoom. The band shows no frame rate: the
//         mockup draws none, and a developer reads it off the board's band.
//
// DOM Leptos, like every other E3 chrome surface (context menu, filter popover,
// the context panel, Find&Replace) -- not a canvas `DrawSurface` band.
// ============================================================================

use crate::message::CellFloat;
use crate::render::Gridlines;
use crate::ui::grid::{GridLook, HeaderStrips};
use ambre_chrome::{Pressed, ViewToggle, ZoomChip};
use ambre_client_core::{Grouping, NumberForms};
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
/// overflows does (`TRAME-UI-179`). The whole part groups its thousands as
/// the shown locale groups them, and with a comma under no locale
/// (`TRAME-UI-205`).
fn fmt_num(v: Option<Bounded<CellFloat>>, forms: &NumberForms) -> String {
    let Some(v) = v.map(Bounded::get) else {
        return "#NUM!".to_owned();
    };
    let canonical = if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v:.0}")
    } else {
        format!("{v:.2}")
    };
    if !forms.is_neutral() {
        return forms.localize(&canonical, Grouping::Grouped);
    }
    // No locale: the whole part takes a comma between groups of three.
    let (sign, unsigned) = canonical
        .strip_prefix('-')
        .map_or(("", canonical.as_str()), |rest| ("-", rest));
    let (whole, fraction) = unsigned
        .split_once('.')
        .map_or((unsigned, None), |(w, f)| (w, Some(f)));
    let mut out = String::with_capacity(canonical.len() + whole.len() / 3);
    out.push_str(sign);
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    if let Some(fraction) = fraction {
        out.push('.');
        out.push_str(fraction);
    }
    out
}

/// The status bar component: the sheet tabs, the selection aggregates, the
/// Gridlines and Headers toggles, and a clickable grid zoom menu. `stats` is
/// `None` for a single-cell selection. `zoom` is the shared grid zoom factor
/// (`1.0` = 100%): the menu writes it and the canvas view polls it each frame.
/// `look` is the shared look of the grid, which the two toggles write and the
/// view polls the same way (`CHROME-276`).
#[component]
pub fn StatusBar(
    stats: RwSignal<Option<SelStats>>,
    zoom: RwSignal<Scale<Doc, View>>,
    look: RwSignal<GridLook>,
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
        // The forms the cells show in, so a figure groups as they do.
        let forms = locale.with(|l| {
            l.as_ref().map_or(NumberForms::NEUTRAL, |l| {
                l.reader.shown(&l.document).forms()
            })
        });
        stats.get().and_then(|s| s.numbers).map(|n| {
            view! {
                <span class="stat">{ambre_commands::trf!("Sum {}", "Somme {}", fmt_num(n.sum(), &forms))}</span>
                <span class="stat">{ambre_commands::trf!("Average {}", "Moyenne {}", fmt_num(n.avg(), &forms))}</span>
            }
        })
    };
    // The two toggles of how this user sees the grid, as the mockup labels
    // them (`CHROME-272`, `CHROME-276`). Each writes the view state alone.
    let gridlines = view! {
        <ViewToggle
            icon=icondata::LuGrid3x3
            label=ambre_commands::tr!("Gridlines", "Quadrillage")
            title=ambre_commands::tr!("Show gridlines", "Afficher le quadrillage")
            pressed=Signal::derive(move || {
                Pressed::from_bool(look.with(|l| l.gridlines == Gridlines::Shown))
            })
            on_press=Callback::new(move |()| {
                look.update(|l| {
                    l.gridlines = match l.gridlines {
                        Gridlines::Shown => Gridlines::Hidden,
                        Gridlines::Hidden => Gridlines::Shown,
                    };
                });
            })
        />
    };
    let headers = view! {
        <ViewToggle
            icon=icondata::LuTable
            label=ambre_commands::tr!("Headers", "En-t\u{ea}tes")
            title=ambre_commands::tr!("Show headers", "Afficher les en-t\u{ea}tes")
            pressed=Signal::derive(move || {
                Pressed::from_bool(look.with(|l| l.headers == HeaderStrips::Shown))
            })
            on_press=Callback::new(move |()| {
                look.update(|l| {
                    l.headers = match l.headers {
                        HeaderStrips::Shown => HeaderStrips::Hidden,
                        HeaderStrips::Hidden => HeaderStrips::Shown,
                    };
                });
            })
        />
    };
    // Fit to window is always offered. The zoom to the selection frames a
    // range, so it shows while one is selected (`CHROME-271`, `CHROME-278`).
    let foot: Vec<ambre_chrome::ZoomFoot> = on_command.map_or_else(Vec::new, |_| {
        [
            (
                super::commands::FIT_WINDOW,
                Signal::stored(ambre_core::Availability::Enabled),
            ),
            (
                super::commands::ZOOM_TO_SELECTION,
                Signal::derive(move || {
                    ambre_core::Availability::from_bool(stats.with(Option::is_some))
                }),
            ),
        ]
        .into_iter()
        .filter_map(|(id, availability)| {
            ambre_chrome::commands::find(super::commands::COMMANDS, id).map(|command| {
                ambre_chrome::ZoomFoot {
                    command,
                    availability,
                }
            })
        })
        .collect()
    });

    view! {
        // The sheet tabs take the room the band leaves, so a long list
        // scrolls and never pushes the zoom off the band (`CHROME-162`).
        <div class="statusbar-tabs">{tabs.run()}</div>
        <span class="statusbar-stats">{aggregates}</span>
        {notice}
        // The spacer pushes the toggles and the zoom to the right end, as the
        // mockup lays its band out.
        <span class="spacer"></span>
        {gridlines}
        {headers}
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
